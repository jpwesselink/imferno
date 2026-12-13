//! TTML validity of a timed text document: what makes a well-formed XML
//! document a valid TTML Document Instance. SMPTE-TT (ST 2052-1:2010, which
//! ST 2067-2:2013 cites) is a profile of TTML 1.0 (18 November 2010), so
//! its documents are TTML 1.0 Document Instances; IMSC 1.0 (ST
//! 2067-2:2016) asks for a TTML1 Document Instance (TTML1 Second Edition,
//! 24 September 2013, the edition IMSC 1.0 cites), IMSC 1.1 (ST
//! 2067-2:2020) for a TTML2 one (TTML2, 8 November 2018). The tables below
//! are built from the element and attribute definitions of each edition's
//! text, not from its schemas, which no edition makes normative for
//! validity.
//!
//! TTML 1.0 has the vocabulary, content models, attributes, pruning (§4)
//! and value syntax of the TTML1 Second Edition tables, but for three
//! things its text writes otherwise: a <familyName> is a <string> (any
//! characters but quotes, and no comma) or a <quotedString> (no escapes,
//! and it may be empty); linear white space may come between the tokens
//! of any TT Style or TT Parameter value (§8.2, §6.2), the tokens being
//! those of the 2010 grammars, so "10 px", "125 %", "rgb (1,2,3)" and
//! "# ff00ff" are taken; and a ttm:agent or ttm:actor agent reference may
//! name any ttm:agent element of the document (§12.2.1), not only a
//! significant one.
//!
//! [`Validity`] is fed the elements and text of the document as the XML
//! reader meets them, as [`crate::mxf::ttml_imsc::Scan`] is. It checks:
//!
//! - Namespaces in XML, over the whole document: undeclared prefixes,
//!   names that are not qualified names, the prefix xmlns on an element,
//!   an empty prefix declaration, and two attributes of one element with
//!   the same expanded name.
//! - The content model of each element of the edition's vocabulary, after
//!   the pruning of TTML1 §4 / TTML2 §4: an element whose name is not of
//!   the vocabulary is pruned with all it holds, and is not reported.
//! - Under TTML1 (IMSC 1.0) only, an attribute in a TT namespace (or
//!   unqualified) that the element does not define: TTML1 Second Edition
//!   prunes only attributes outside the TT namespaces, so such an
//!   attribute remains; TTML2 prunes it, and so does the TTML1 Third
//!   Edition, which is why it is a warning.
//! - Required attributes, the value syntax of each attribute the element
//!   defines, xml:id syntax and uniqueness, and the IDREF attributes
//!   (style, region, ttm:agent, agent, and under TTML2 animate) naming an
//!   element of the right kind, and loops of chained style references.
//!
//! Memory is bounded: per open element a small frame (the reader already
//! keeps one per open element), at most [`MAX_IDS`] xml:id values and
//! [`MAX_REFS`] references, at most [`MAX_PLACES`] places per rule. Each
//! attribute value is read once, in time linear in its length.

use std::collections::{HashMap, HashSet};

use crate::catalogue::imsc1::{self, Imsc1Edition};
use crate::catalogue::st2052_1::{self, St2052_1Edition};
use crate::diagnostics::rule::{Edition, Rule};
use crate::mxf::ttml_imsc::{clip, Finding, Places, MAX_PLACES, TTP_NS, TTS_NS, TT_NS, XML_NS};

const TTM_NS: &str = "http://www.w3.org/ns/ttml#metadata";
/// TTML2 §5.1: the TT Audio Style namespace, one of the TT Style
/// Namespaces.
const TTA_NS: &str = "http://www.w3.org/ns/ttml#audio";

/// Most xml:id values kept; past it no reference is reported as naming
/// no element.
pub const MAX_IDS: usize = 65_536;
/// Most IDREFs kept for resolving at the end.
pub const MAX_REFS: usize = 65_536;

/// The elements of the TTML1 and TTML2 vocabularies (TTML1 Table 3,
/// TTML2 Table 5-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum El {
    Tt,
    Head,
    Body,
    Div,
    P,
    Span,
    Br,
    Styling,
    Style,
    Layout,
    Region,
    Set,
    Metadata,
    Title,
    Desc,
    Copyright,
    Agent,
    Name,
    Actor,
    Profile,
    Features,
    Feature,
    Extensions,
    Extension,
    // TTML2 only.
    Animate,
    Animation,
    Audio,
    Chunk,
    Data,
    Font,
    Image,
    Resources,
    Source,
    Initial,
    Item,
}

use El::*;

/// The element of the vocabulary of the edition (`v2`: TTML2) with this
/// expanded name, if any.
fn element(v2: bool, ns: &str, local: &str) -> Option<El> {
    let el = match (ns, local) {
        (TT_NS, "tt") => Tt,
        (TT_NS, "head") => Head,
        (TT_NS, "body") => Body,
        (TT_NS, "div") => Div,
        (TT_NS, "p") => P,
        (TT_NS, "span") => Span,
        (TT_NS, "br") => Br,
        (TT_NS, "styling") => Styling,
        (TT_NS, "style") => Style,
        (TT_NS, "layout") => Layout,
        (TT_NS, "region") => Region,
        (TT_NS, "set") => Set,
        (TT_NS, "metadata") => Metadata,
        (TTM_NS, "title") => Title,
        (TTM_NS, "desc") => Desc,
        (TTM_NS, "copyright") => Copyright,
        (TTM_NS, "agent") => Agent,
        (TTM_NS, "name") => Name,
        (TTM_NS, "actor") => Actor,
        (TTP_NS, "profile") => Profile,
        (TTP_NS, "features") => Features,
        (TTP_NS, "feature") => Feature,
        (TTP_NS, "extensions") => Extensions,
        (TTP_NS, "extension") => Extension,
        (TT_NS, "animate") if v2 => Animate,
        (TT_NS, "animation") if v2 => Animation,
        (TT_NS, "audio") if v2 => Audio,
        (TT_NS, "chunk") if v2 => Chunk,
        (TT_NS, "data") if v2 => Data,
        (TT_NS, "font") if v2 => Font,
        (TT_NS, "image") if v2 => Image,
        (TT_NS, "resources") if v2 => Resources,
        (TT_NS, "source") if v2 => Source,
        (TT_NS, "initial") if v2 => Initial,
        (TTM_NS, "item") if v2 => Item,
        _ => return None,
    };
    Some(el)
}

/// The name of an element as the text writes it.
fn el_name(el: El) -> &'static str {
    match el {
        Tt => "tt",
        Head => "head",
        Body => "body",
        Div => "div",
        P => "p",
        Span => "span",
        Br => "br",
        Styling => "styling",
        Style => "style",
        Layout => "layout",
        Region => "region",
        Set => "set",
        Metadata => "metadata",
        Title => "ttm:title",
        Desc => "ttm:desc",
        Copyright => "ttm:copyright",
        Agent => "ttm:agent",
        Name => "ttm:name",
        Actor => "ttm:actor",
        Profile => "ttp:profile",
        Features => "ttp:features",
        Feature => "ttp:feature",
        Extensions => "ttp:extensions",
        Extension => "ttp:extension",
        Animate => "animate",
        Animation => "animation",
        Audio => "audio",
        Chunk => "chunk",
        Data => "data",
        Font => "font",
        Image => "image",
        Resources => "resources",
        Source => "source",
        Initial => "initial",
        Item => "ttm:item",
    }
}

// ── Content models (TTML1 §7–§12 and Table 4, TTML2 §6–§14 and Table
// 5-4) ──

/// One term of a sequence: any of `of`, zero or more times (`one`: at
/// most once).
#[derive(Debug)]
struct Part {
    of: &'static [El],
    one: bool,
}

macro_rules! any {
    ($of:expr) => {
        Part {
            of: $of,
            one: false,
        }
    };
}

macro_rules! opt {
    ($of:expr) => {
        Part { of: $of, one: true }
    };
}

/// A content specification.
#[derive(Debug)]
enum Content {
    /// EMPTY: no element and no text (white space is pruned).
    Empty,
    /// #PCDATA only.
    Text,
    /// A sequence of terms; `true` when text may come anywhere among them
    /// (mixed content).
    Seq(&'static [Part], bool),
    /// Any of these elements, in any order and number.
    Any(&'static [El]),
}

/// Metadata.class (TTML1 Table 4; TTML2 Table 5-4 adds ttm:item).
const META1: &[El] = &[Metadata, Agent, Copyright, Desc, Title];
const META2: &[El] = &[Metadata, Agent, Copyright, Desc, Item, Title];
const ANIM1: &[El] = &[Set];
const ANIM2: &[El] = &[Animate, Set];

fn content(v2: bool, el: El) -> Content {
    use Content::*;
    if !v2 {
        return match el {
            Tt => Seq(&[opt!(&[Head]), opt!(&[Body])], false),
            Head => Seq(
                &[
                    any!(META1),
                    any!(&[Profile]),
                    opt!(&[Styling]),
                    opt!(&[Layout]),
                ],
                false,
            ),
            Body => Seq(&[any!(META1), any!(ANIM1), any!(&[Div])], false),
            Div => Seq(&[any!(META1), any!(ANIM1), any!(&[Div, P])], false),
            P | Span => Seq(&[any!(META1), any!(ANIM1), any!(&[Span, Br])], true),
            Br => Seq(&[any!(META1), any!(ANIM1)], false),
            Styling => Seq(&[any!(META1), any!(&[Style])], false),
            Style | Actor => Empty,
            Layout => Seq(&[any!(META1), any!(&[Region])], false),
            Region => Seq(&[any!(META1), any!(ANIM1), any!(&[Style])], false),
            Set => Seq(&[any!(META1)], false),
            Metadata => Any(&[Actor, Agent, Copyright, Desc, Name, Title]),
            Title | Desc | Copyright | Name | Feature | Extension => Text,
            Agent => Seq(&[any!(&[Name]), opt!(&[Actor])], false),
            Profile => Seq(
                &[any!(META1), any!(&[Features]), any!(&[Extensions])],
                false,
            ),
            Features => Seq(&[any!(META1), any!(&[Feature])], false),
            Extensions => Seq(&[any!(META1), any!(&[Extension])], false),
            // Not of the TTML1 vocabulary: never met.
            _ => Any(&[]),
        };
    }
    match el {
        Tt => Seq(&[opt!(&[Head]), opt!(&[Body])], false),
        Head => Seq(
            &[
                any!(META2),
                any!(&[Profile]),
                opt!(&[Resources]),
                opt!(&[Styling]),
                opt!(&[Layout]),
                opt!(&[Animation]),
            ],
            false,
        ),
        Body => Seq(&[any!(META2), any!(ANIM2), any!(&[Div])], false),
        Div => Seq(
            &[
                any!(META2),
                any!(ANIM2),
                opt!(&[Region]),
                any!(&[Div, P, Audio, Image]),
            ],
            false,
        ),
        P => Seq(
            &[
                any!(META2),
                any!(ANIM2),
                opt!(&[Region]),
                any!(&[Span, Br, Audio, Image]),
            ],
            true,
        ),
        Span => Seq(
            &[any!(META2), any!(ANIM2), any!(&[Span, Br, Audio, Image])],
            true,
        ),
        Br => Seq(&[any!(META2), any!(ANIM2)], false),
        Styling => Seq(&[any!(META2), any!(&[Initial]), any!(&[Style])], false),
        Style | Initial | Set | Animate => Seq(&[any!(META2)], false),
        Layout => Seq(&[any!(META2), any!(&[Region])], false),
        Region => Seq(&[any!(META2), any!(ANIM2), any!(&[Style])], false),
        Animation => Seq(&[any!(META2), any!(ANIM2)], false),
        Metadata => Any(&[Data, Actor, Agent, Copyright, Desc, Item, Name, Title]),
        Title | Desc | Copyright | Name | Feature | Extension | Chunk => Text,
        Actor => Empty,
        Agent => Seq(&[any!(&[Name]), opt!(&[Actor])], false),
        // (ttp:features*, ttp:extensions*) | ttp:profile*: the choice is
        // checked at the end tag.
        Profile => Seq(
            &[
                any!(META2),
                any!(&[Features]),
                any!(&[Extensions]),
                any!(&[Profile]),
            ],
            false,
        ),
        Features => Seq(&[any!(META2), any!(&[Feature])], false),
        Extensions => Seq(&[any!(META2), any!(&[Extension])], false),
        Audio | Image => Seq(&[any!(META2), any!(ANIM2), any!(&[Source])], false),
        Font => Seq(&[any!(META2), any!(&[Source])], false),
        // #PCDATA | (Metadata.class*, chunk+) | (Metadata.class*, source+):
        // the choice is checked at the end tag.
        Data => Seq(&[any!(META2), any!(&[Chunk]), any!(&[Source])], true),
        Resources => Seq(&[any!(META2), any!(&[Data, Audio, Image, Font])], false),
        Source => Seq(&[any!(META2), opt!(&[Data])], false),
        // #PCDATA | ttm:item*: checked at the end tag.
        Item => Seq(&[any!(&[Item])], true),
    }
}

fn allows_text(c: &Content) -> bool {
    matches!(c, Content::Text | Content::Seq(_, true))
}

// ── Attributes each element defines ──

/// The TT Style attributes of TTML1 (Table 5, §8.2).
const TTS1: &[&str] = &[
    "backgroundColor",
    "color",
    "direction",
    "display",
    "displayAlign",
    "extent",
    "fontFamily",
    "fontSize",
    "fontStyle",
    "fontWeight",
    "lineHeight",
    "opacity",
    "origin",
    "overflow",
    "padding",
    "showBackground",
    "textAlign",
    "textDecoration",
    "textOutline",
    "unicodeBidi",
    "visibility",
    "wrapOption",
    "writingMode",
    "zIndex",
];

/// The TT Style attributes of TTML2 (Table 5-5, §10.2).
const TTS2: &[&str] = &[
    "backgroundClip",
    "backgroundColor",
    "backgroundExtent",
    "backgroundImage",
    "backgroundOrigin",
    "backgroundPosition",
    "backgroundRepeat",
    "border",
    "bpd",
    "color",
    "direction",
    "disparity",
    "display",
    "displayAlign",
    "extent",
    "fontFamily",
    "fontKerning",
    "fontSelectionStrategy",
    "fontShear",
    "fontSize",
    "fontStyle",
    "fontVariant",
    "fontWeight",
    "ipd",
    "letterSpacing",
    "lineHeight",
    "lineShear",
    "luminanceGain",
    "opacity",
    "origin",
    "overflow",
    "padding",
    "position",
    "ruby",
    "rubyAlign",
    "rubyPosition",
    "rubyReserve",
    "shear",
    "showBackground",
    "textAlign",
    "textCombine",
    "textDecoration",
    "textEmphasis",
    "textOrientation",
    "textOutline",
    "textShadow",
    "unicodeBidi",
    "visibility",
    "wrapOption",
    "writingMode",
    "zIndex",
];

/// The TT Audio Style attributes of TTML2 (§10.2.53 to §10.2.56).
const TTA2: &[&str] = &["gain", "pan", "pitch", "speak"];

/// The TT Parameter attributes of TTML1 (§6.2).
const TTP1: &[&str] = &[
    "cellResolution",
    "clockMode",
    "dropMode",
    "frameRate",
    "frameRateMultiplier",
    "markerMode",
    "pixelAspectRatio",
    "profile",
    "subFrameRate",
    "tickRate",
    "timeBase",
];

/// The TT Parameter attributes of TTML2 (§6.2, §7.2).
const TTP2: &[&str] = &[
    "cellResolution",
    "clockMode",
    "contentProfileCombination",
    "contentProfiles",
    "displayAspectRatio",
    "dropMode",
    "frameRate",
    "frameRateMultiplier",
    "inferProcessorProfileMethod",
    "inferProcessorProfileSource",
    "markerMode",
    "permitFeatureNarrowing",
    "permitFeatureWidening",
    "pixelAspectRatio",
    "processorProfileCombination",
    "processorProfiles",
    "profile",
    "subFrameRate",
    "tickRate",
    "timeBase",
    "validation",
    "validationAction",
];

/// The TT Metadata attributes (TTML1 §12.2, TTML2 §14.2).
const TTM: &[&str] = &["agent", "role"];

/// The namespace class of an attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ns {
    /// No namespace.
    Unq,
    Tts,
    Tta,
    Ttp,
    Ttm,
    /// The TT namespace itself, or one of the TT namespaces that define no
    /// attributes (Table 1 / Table 5-1).
    TtOther,
    Xml,
    /// Not a TT namespace, nor the XML namespace.
    Foreign,
}

fn ns_class(v2: bool, ns: &str) -> Ns {
    match ns {
        "" => Ns::Unq,
        TTS_NS => Ns::Tts,
        TTA_NS if v2 => Ns::Tta,
        TTP_NS => Ns::Ttp,
        TTM_NS => Ns::Ttm,
        XML_NS => Ns::Xml,
        TT_NS
        | "http://www.w3.org/ns/ttml/profile/"
        | "http://www.w3.org/ns/ttml/feature/"
        | "http://www.w3.org/ns/ttml/extension/" => Ns::TtOther,
        "http://www.w3.org/ns/ttml#isd" | "http://www.w3.org/ns/ttml/resource/" if v2 => {
            Ns::TtOther
        }
        _ => Ns::Foreign,
    }
}

/// The unqualified attributes an element defines (TTML1 §6–§12, TTML2
/// §6–§14, the XML Representation of each element).
fn unqualified(v2: bool, el: El) -> &'static [&'static str] {
    if !v2 {
        return match el {
            Body | Div | P | Span => &["begin", "dur", "end", "region", "style", "timeContainer"],
            Br | Style => &["style"],
            Region => &["begin", "dur", "end", "style", "timeContainer"],
            Set => &["begin", "dur", "end"],
            Agent | Name => &["type"],
            Actor => &["agent"],
            Profile => &["use"],
            Feature | Extension => &["value"],
            _ => &[],
        };
    }
    match el {
        Body | Div | P | Span => &[
            "animate",
            "begin",
            "condition",
            "dur",
            "end",
            "region",
            "style",
            "timeContainer",
        ],
        Br => &["condition", "style"],
        Audio => &[
            "animate",
            "begin",
            "clipBegin",
            "clipEnd",
            "condition",
            "dur",
            "end",
            "src",
            "style",
            "timeContainer",
            "type",
        ],
        Image => &[
            "animate",
            "begin",
            "condition",
            "dur",
            "end",
            "region",
            "src",
            "style",
            "timeContainer",
            "type",
        ],
        Chunk => &["condition", "encoding", "length"],
        Data => &["condition", "encoding", "format", "length", "src", "type"],
        Font => &[
            "condition",
            "family",
            "range",
            "src",
            "style",
            "type",
            "weight",
        ],
        Source => &["condition", "format", "src", "type"],
        Initial | Metadata | Title | Desc | Copyright => &["condition"],
        Style => &["condition", "style"],
        Region => &[
            "animate",
            "begin",
            "condition",
            "dur",
            "end",
            "style",
            "timeContainer",
        ],
        Animate => &[
            "begin",
            "calcMode",
            "condition",
            "dur",
            "end",
            "fill",
            "keySplines",
            "keyTimes",
            "repeatCount",
        ],
        Set => &["begin", "condition", "dur", "end", "fill", "repeatCount"],
        Actor => &["agent", "condition"],
        Agent | Name => &["condition", "type"],
        Item => &["condition", "name"],
        Profile => &["combine", "designator", "type", "use"],
        Feature | Extension => &["extends", "restricts", "value"],
        _ => &[],
    }
}

/// Whether `el` defines the attribute `local` of namespace class `ns`. The
/// XML namespace is not asked: its attributes are not reported.
fn allows(v2: bool, el: El, ns: Ns, local: &str) -> bool {
    let tts = if v2 { TTS2 } else { TTS1 };
    let styled = if v2 {
        matches!(
            el,
            Body | Div | P | Span | Br | Audio | Image | Initial | Style | Region | Animate | Set
        )
    } else {
        matches!(el, Body | Div | P | Span | Br | Style | Region | Set)
    };
    match ns {
        Ns::Unq => unqualified(v2, el).contains(&local),
        Ns::Tts => (styled && tts.contains(&local)) || (el == Tt && local == "extent"),
        Ns::Tta => styled && TTA2.contains(&local),
        Ns::Ttp => el == Tt && (if v2 { TTP2 } else { TTP1 }).contains(&local),
        Ns::Ttm => {
            let all = if v2 {
                matches!(el, Body | Div | P | Span | Br | Audio | Image | Metadata)
            } else {
                matches!(el, Body | Div | P | Span | Br | Metadata)
            };
            (all && TTM.contains(&local)) || (el == Region && local == "role")
        }
        Ns::TtOther => false,
        Ns::Xml | Ns::Foreign => true,
    }
}

/// TTML1: whether `el` takes attributes of namespace class `ns` at all,
/// with local name `local` (TTML1 §7–§12, the XML Representation of each
/// element: {any attribute in TT Parameter namespace} on tt, {any attribute
/// in TT Style namespace} on the content elements, style, region and set,
/// {any attribute in TT Metadata namespace} on the content elements and
/// metadata). An attribute of such a namespace whose local name TTML1 does
/// not define is accepted here, and its value not checked.
fn accepts_v1(el: El, ns: Ns, local: &str) -> bool {
    match ns {
        Ns::Unq => unqualified(false, el).contains(&local),
        Ns::Tts => {
            matches!(el, Body | Div | P | Span | Br | Style | Region | Set)
                || (el == Tt && local == "extent")
        }
        Ns::Ttp => el == Tt,
        Ns::Ttm => {
            matches!(el, Body | Div | P | Span | Br | Metadata) || (el == Region && local == "role")
        }
        Ns::Tta | Ns::TtOther => false,
        Ns::Xml | Ns::Foreign => true,
    }
}

// ── Value syntax ──

fn lwsp(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// The parts of `v` between white space, a part running on to its
/// closing parenthesis whatever it holds; `None` when the parentheses do
/// not match.
fn tokens(v: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start: Option<usize> = None;
    for (i, c) in v.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1)?,
            _ => {}
        }
        if lwsp(c) && depth == 0 {
            if let Some(s) = start.take() {
                out.push(&v[s..i]);
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if depth != 0 {
        return None;
    }
    if let Some(s) = start {
        out.push(&v[s..]);
    }
    Some(out)
}

/// [`tokens`], with a quoted string (double or single quotes, a backslash
/// escaping the character after it) one part whatever it holds; `None`
/// when a quote is not closed or the parentheses do not match.
fn quoted_tokens(v: &str) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut start: Option<usize> = None;
    for (i, c) in v.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1)?,
            _ => {}
        }
        if lwsp(c) && depth == 0 {
            if let Some(s) = start.take() {
                out.push(&v[s..i]);
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if depth != 0 || quote.is_some() {
        return None;
    }
    if let Some(s) = start {
        out.push(&v[s..]);
    }
    Some(out)
}

/// `v` split at commas outside parentheses.
fn commas(v: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (i, c) in v.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(&v[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&v[start..]);
    out
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// <non-negative-number>: digits, or digits* "." digits+.
fn non_negative_number(s: &str) -> bool {
    match s.split_once('.') {
        None => digits(s),
        Some((w, f)) => (w.is_empty() || digits(w)) && digits(f),
    }
}

/// <number>: an optional sign and a non-negative number.
fn number(s: &str) -> bool {
    non_negative_number(s.strip_prefix(['+', '-']).unwrap_or(s))
}

fn integer(s: &str) -> bool {
    digits(s.strip_prefix(['+', '-']).unwrap_or(s))
}

fn percentage(s: &str) -> bool {
    s.strip_suffix('%').is_some_and(number)
}

/// <length>: a number with a unit (px, em, c; TTML2 also rw, rh) or a
/// percentage.
fn length(v2: bool, s: &str) -> bool {
    if percentage(s) {
        return true;
    }
    let units: &[&str] = if v2 {
        &["px", "em", "rw", "rh", "c"]
    } else {
        &["px", "em", "c"]
    };
    units.iter().any(|u| s.strip_suffix(u).is_some_and(number))
}

/// xsd:float (the <alpha> of TTML1 §8.3.2 and TTML2 §10.3.2).
fn float(s: &str) -> bool {
    if matches!(s, "INF" | "-INF" | "+INF" | "NaN") {
        return true;
    }
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    let (mantissa, exp) = match s.find(['e', 'E']) {
        Some(i) => (&s[..i], Some(&s[i + 1..])),
        None => (s, None),
    };
    let m_ok = match mantissa.split_once('.') {
        None => digits(mantissa),
        Some((w, f)) => (digits(w) && (f.is_empty() || digits(f))) || (w.is_empty() && digits(f)),
    };
    m_ok && exp.is_none_or(integer)
}

const NAMED_COLORS: &[&str] = &[
    "transparent",
    "black",
    "silver",
    "gray",
    "white",
    "maroon",
    "red",
    "purple",
    "fuchsia",
    "magenta",
    "green",
    "lime",
    "olive",
    "yellow",
    "navy",
    "blue",
    "teal",
    "aqua",
    "cyan",
];

/// <color> (TTML1 §8.3.2, TTML2 §10.3.6). White space around the
/// components of rgb() and rgba() is taken under both editions (TTML1
/// Second Edition has none in its grammar; its Third Edition clarifies
/// that it is allowed), and keywords in any case.
fn color(s: &str) -> bool {
    if let Some(hex) = s.strip_prefix('#') {
        return matches!(hex.len(), 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    let lower = s.to_ascii_lowercase();
    let comps = |inner: &str, n: usize| {
        let parts: Vec<&str> = inner.split(',').collect();
        parts.len() == n
            && parts.iter().all(|p| {
                let p = p.trim_matches(lwsp);
                digits(p) && p.parse::<u32>().is_ok_and(|v| v <= 255)
            })
    };
    if let Some(inner) = lower
        .strip_prefix("rgba(")
        .and_then(|r| r.strip_suffix(')'))
    {
        return comps(inner, 4);
    }
    if let Some(inner) = lower.strip_prefix("rgb(").and_then(|r| r.strip_suffix(')')) {
        return comps(inner, 3);
    }
    NAMED_COLORS.contains(&lower.as_str())
}

/// A quoted string, in double or single quotes, a backslash escaping the
/// character after it (the quoted-string of TTML1 §8.3.5 <familyName>,
/// TTML2 §8.3.13 <quoted-string>). TTML1 Second Edition wants at least
/// one character between the quotes; TTML2 takes an empty one.
fn quoted_string(v2: bool, s: &str) -> bool {
    let Some(q) = s.chars().next().filter(|c| *c == '"' || *c == '\'') else {
        return false;
    };
    let Some(inner) = s[1..].strip_suffix(q) else {
        return false;
    };
    let mut chars = inner.chars();
    let mut n = 0;
    while let Some(c) = chars.next() {
        n += 1;
        if c == q {
            return false;
        }
        if c == '\\' && chars.next().is_none() {
            return false;
        }
    }
    v2 || n > 0
}

/// A <familyName> or <genericFamilyName> (TTML1 §8.3.5, §8.3.6; TTML2
/// §10.3.15, §10.3.19):
/// a quoted string, or identifiers separated by white space.
fn family(v2: bool, s: &str) -> bool {
    let s = s.trim_matches(lwsp);
    if s.starts_with(['"', '\'']) {
        return quoted_string(v2, s);
    }
    if s.is_empty() {
        return false;
    }
    s.split(lwsp).filter(|w| !w.is_empty()).all(identifier)
}

fn identifier(w: &str) -> bool {
    let non_ascii = |c: char| c as u32 > 0x9f;
    let mut chars = w.strip_prefix('-').unwrap_or(w).chars();
    let mut first = true;
    while let Some(c) = chars.next() {
        let ok = if c == '\\' {
            chars.next().is_some()
        } else if first {
            c.is_ascii_alphabetic() || c == '_' || non_ascii(c)
        } else {
            c.is_ascii_alphanumeric() || c == '_' || c == '-' || non_ascii(c)
        };
        if !ok {
            return false;
        }
        first = false;
    }
    !first
}

/// A list of font families, separated by commas. White space around the
/// commas is taken under both editions (TTML1 Second Edition has none in
/// its grammar; its Third Edition clarifies that it is allowed).
fn families(v2: bool, s: &str) -> bool {
    // Commas inside a quoted family do not separate.
    let mut parts = Vec::new();
    let (mut start, mut quote) = (0usize, None::<char>);
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match (quote, c) {
            (_, '\\') => escaped = true,
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, ',') => {
                parts.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&s[start..]);
    parts.into_iter().all(|p| family(v2, p))
}

/// tts:fontFamily as TTML 1.0 writes it (§8.2.8, §8.3.5, §8.3.11,
/// §8.3.12): families separated by commas, each a <quotedString> (a quote,
/// any characters but that quote, the same quote; no escapes) or a
/// <string> (one or more characters, none a quote; §8.3.5 has it hold no
/// comma), a <genericFamilyName> being a <string>. White space around the
/// commas is taken, as for the other editions.
fn families10(s: &str) -> bool {
    let mut rest = s.trim_matches(lwsp);
    loop {
        let item_end = if let Some(q) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') {
            match rest[1..].find(q) {
                Some(i) => i + 2,
                None => return false,
            }
        } else {
            let end = rest.find(',').unwrap_or(rest.len());
            let item = rest[..end].trim_matches(lwsp);
            if item.is_empty() || item.contains(['"', '\'']) {
                return false;
            }
            end
        };
        let after = rest[item_end..].trim_start_matches(lwsp);
        if after.is_empty() {
            return true;
        }
        let Some(next) = after.strip_prefix(',') else {
            return false;
        };
        rest = next.trim_start_matches(lwsp);
    }
}

/// A TT Style or TT Parameter value of TTML 1.0 with the linear white
/// space taken out that §8.2 and §6.2 allow between the tokens of a value,
/// so that the TTML1 checks read it. The tokens are those of the 2010
/// grammars: a sign ("+" "-") and the number after it, a number and its
/// units ("px" "em" "c") or "%", "#" and the digits after it, "rgb" or
/// "rgba" and "(", and the "(" "," ")" of a function. White space that
/// separates two values of a list (the two <length>s of tts:extent, the
/// columns and rows of ttp:cellResolution) is kept.
fn joined10(v: &str) -> std::borrow::Cow<'_, str> {
    if !v.contains(lwsp) {
        return std::borrow::Cow::Borrowed(v);
    }
    let mut out = String::with_capacity(v.len());
    let mut rest = v;
    loop {
        let i = rest.find(lwsp).unwrap_or(rest.len());
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let after = rest.trim_start_matches(lwsp);
        if after.is_empty() {
            break;
        }
        if !glued10(&out, after) {
            out.push_str(&rest[..rest.len() - after.len()]);
        }
        rest = after;
    }
    std::borrow::Cow::Owned(out)
}

/// Whether white space between `before` and `after` lies between two
/// tokens of one value term (see [`joined10`]), not between two terms.
fn glued10(before: &str, after: &str) -> bool {
    let mut back = before.chars().rev();
    let last = back.next();
    // A sign is a token only where a term starts.
    let sign_start = back
        .next()
        .is_none_or(|c| lwsp(c) || matches!(c, '(' | ','));
    if matches!(last, Some('#' | '(' | ',')) || (matches!(last, Some('+' | '-')) && sign_start) {
        return true;
    }
    if after.starts_with(['(', ',', ')', '%']) {
        return true;
    }
    let next = &after[..after.find(lwsp).unwrap_or(after.len())];
    last.is_some_and(|c| c.is_ascii_digit() || c == '.') && matches!(next, "px" | "em" | "c")
}

fn enumerated(s: &str, values: &[&str]) -> bool {
    values.contains(&s)
}

/// Each token at most once from each group, at least one token, and each
/// token of some group (the `||` of the grammars).
fn any_order(toks: &[&str], groups: &[&[&str]]) -> bool {
    let mut used = vec![false; groups.len()];
    !toks.is_empty()
        && toks
            .iter()
            .all(|t| match groups.iter().position(|g| g.contains(t)) {
                Some(i) if !used[i] => {
                    used[i] = true;
                    true
                }
                _ => false,
            })
}

/// <measure> (TTML2 §10.3.17).
fn measure(s: &str) -> bool {
    matches!(s, "auto" | "fitContent" | "maxContent" | "minContent") || length(true, s)
}

/// <position> (TTML2 §10.3.27).
fn position(toks: &[&str]) -> bool {
    let len = |s: &str| length(true, s);
    let kw_h = |s: &str| matches!(s, "center" | "left" | "right");
    let kw_v = |s: &str| matches!(s, "center" | "top" | "bottom");
    let edge_h = |s: &str| matches!(s, "left" | "right");
    let edge_v = |s: &str| matches!(s, "top" | "bottom");
    match toks {
        [a] => kw_h(a) || len(a) || edge_v(a),
        [a, b] => ((kw_h(a) || len(a)) && (kw_v(b) || len(b))) || (kw_v(a) && kw_h(b)),
        [a, b, c] => {
            (kw_h(a) && edge_v(b) && len(c))
                || (kw_v(a) && edge_h(b) && len(c))
                || (edge_h(a) && len(b) && kw_v(c))
                || (edge_v(a) && len(b) && kw_h(c))
        }
        [a, b, c, d] => {
            (edge_h(a) && len(b) && edge_v(c) && len(d))
                || (edge_v(a) && len(b) && edge_h(c) && len(d))
        }
        _ => false,
    }
}

/// <shadow> (TTML2 §10.3.29).
fn shadow(s: &str) -> bool {
    let Some(toks) = tokens(s) else {
        return false;
    };
    let lens = match toks.last() {
        Some(last) if color(last) => &toks[..toks.len() - 1],
        _ => &toks[..],
    };
    matches!(lens.len(), 2 | 3) && lens.iter().all(|l| length(true, l))
}

/// <emphasis-style> || <emphasis-color> || <emphasis-position> (TTML2
/// §10.3.9, §10.2.44).
fn text_emphasis(toks: &[&str]) -> bool {
    // style keyword, fill, shape, quoted, color, position.
    let mut used = [false; 6];
    for t in toks {
        let g = match *t {
            "none" | "auto" => 0,
            "filled" | "open" => 1,
            "circle" | "dot" | "sesame" => 2,
            "before" | "after" | "outside" => 5,
            "current" => 4,
            _ if quoted_string(true, t) => 3,
            _ if color(t) => 4,
            _ => return false,
        };
        if used[g] {
            return false;
        }
        used[g] = true;
    }
    // A style keyword or a quoted string is the whole style.
    let styles = [used[0], used[1] || used[2], used[3]];
    !toks.is_empty() && styles.iter().filter(|u| **u).count() <= 1
}

/// <border> (TTML2 §10.3.4).
fn border(toks: &[&str]) -> bool {
    let mut used = [false; 4];
    for t in toks {
        let g = if matches!(*t, "thin" | "medium" | "thick") || length(true, t) {
            0
        } else if matches!(*t, "none" | "dotted" | "dashed" | "solid" | "double") {
            1
        } else if color(t) {
            2
        } else if radii(t) {
            3
        } else {
            return false;
        };
        if used[g] {
            return false;
        }
        used[g] = true;
    }
    !toks.is_empty()
}

fn radii(t: &str) -> bool {
    let Some(inner) = t.strip_prefix("radii(").and_then(|r| r.strip_suffix(')')) else {
        return false;
    };
    let parts: Vec<&str> = inner.split(',').map(|p| p.trim_matches(lwsp)).collect();
    matches!(parts.len(), 1 | 2) && parts.iter().all(|p| length(true, p))
}

/// <unicode-range> (TTML2 §9.3.5).
fn unicode_range(s: &str) -> bool {
    s.split(',').all(|r| {
        let r = r.trim_matches(lwsp);
        let point = |p: &str| {
            p.strip_prefix(['U', 'u'])
                .and_then(|p| p.strip_prefix('+'))
                .is_some_and(|h| {
                    (1..=6).contains(&h.len())
                        && h.bytes().all(|b| b.is_ascii_hexdigit() || b == b'?')
                })
        };
        match r.split_once('-') {
            Some((a, b)) => point(a) && point(b),
            None => point(r),
        }
    })
}

/// A coordinate or time of <key-splines> and <key-times>: a number from 0
/// to 1 without sign.
fn unit_interval(s: &str) -> bool {
    non_negative_number(s) && s.parse::<f64>().is_ok_and(|v| (0.0..=1.0).contains(&v))
}

/// The parameters of the root element a time expression depends on.
#[derive(Debug, Default, Clone, Copy)]
struct TimeParams {
    frame_rate: Option<u64>,
    sub_frame_rate: Option<u64>,
}

/// <timeExpression> (TTML1 §10.3.1) or <time-expression> (TTML2
/// §12.3.1): why `s` is not one, if it is not.
fn time_expression(v2: bool, s: &str, p: TimeParams) -> Result<(), String> {
    const NOT: &str = "not a time expression";
    if v2 {
        if let Some(inner) = s
            .strip_prefix("wallclock(")
            .and_then(|r| r.strip_suffix(')'))
        {
            return if wallclock(inner.trim_matches(lwsp)) {
                Ok(())
            } else {
                Err(NOT.into())
            };
        }
    }
    if s.contains(':') {
        let parts: Vec<&str> = s.splitn(4, ':').collect();
        let [h, m, rest @ ..] = parts.as_slice() else {
            return Err(NOT.into());
        };
        let two = |x: &str| x.len() == 2 && digits(x);
        if !(h.len() >= 2 && digits(h)) || !two(m) {
            return Err(NOT.into());
        }
        let (sec, frames) = match rest {
            [sec] => (*sec, None),
            [sec, frames] => (*sec, Some(*frames)),
            _ => return Err(NOT.into()),
        };
        let (whole, fraction) = match (sec.split_once('.'), frames) {
            (Some((w, f)), None) => (w, Some(f)),
            (None, _) => (sec, None),
            (Some(_), Some(_)) => return Err(NOT.into()),
        };
        if !two(whole) || fraction.is_some_and(|f| !digits(f)) {
            return Err(NOT.into());
        }
        if m.parse::<u32>().unwrap_or(0) > 59 {
            return Err("minutes above 59".into());
        }
        let secs = whole.parse::<u32>().unwrap_or(0);
        let frac_zero = fraction.is_none_or(|f| f.bytes().all(|b| b == b'0'));
        if secs > 60 || (secs == 60 && !frac_zero) {
            return Err("seconds above 60".into());
        }
        if let Some(fr) = frames {
            let (f, sub) = match fr.split_once('.') {
                Some((f, sub)) => (f, Some(sub)),
                None => (fr, None),
            };
            if !(f.len() >= 2 && digits(f)) || sub.is_some_and(|s| !digits(s)) {
                return Err(NOT.into());
            }
            if let Some(rate) = p.frame_rate {
                if f.parse::<u64>().map_or(true, |f| f >= rate) {
                    return Err(format!("frames not below ttp:frameRate {rate}"));
                }
            }
            if let (Some(sub), Some(rate)) = (sub, p.sub_frame_rate) {
                if sub.parse::<u64>().map_or(true, |s| s >= rate) {
                    return Err(format!("sub-frames not below ttp:subFrameRate {rate}"));
                }
            }
        }
        return Ok(());
    }
    let count = s.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let metric = &s[count.len()..];
    if !matches!(metric, "h" | "m" | "s" | "ms" | "f" | "t") {
        return Err(NOT.into());
    }
    let ok = match count.split_once('.') {
        None => digits(count),
        Some((w, f)) => digits(w) && digits(f),
    };
    if ok {
        Ok(())
    } else {
        Err(NOT.into())
    }
}

/// The inside of wallclock( ) (TTML2 §12.3.1): a date, a time, or both.
fn wallclock(s: &str) -> bool {
    let date = |d: &str| {
        let p: Vec<&str> = d.split('-').collect();
        p.len() == 3
            && p[0].len() == 4
            && digits(p[0])
            && p[1].len() == 2
            && digits(p[1])
            && p[2].len() == 2
            && digits(p[2])
    };
    let time = |t: &str| {
        let p: Vec<&str> = t.split(':').collect();
        let two = |x: &str| x.len() == 2 && digits(x);
        match p.as_slice() {
            [h, m] => two(h) && two(m),
            [h, m, s] => {
                two(h)
                    && two(m)
                    && match s.split_once('.') {
                        Some((w, f)) => two(w) && digits(f),
                        None => two(s),
                    }
            }
            _ => false,
        }
    };
    match s.split_once('T') {
        Some((d, t)) => date(d) && time(t),
        None => date(s) || time(s),
    }
}

/// An NCName (Namespaces in XML 1.0 [4]): an XML Name without a colon.
fn ncname(s: &str) -> bool {
    !s.contains(':') && crate::mxf::ttml::xml_name(s)
}

/// Two whole numbers separated by white space, neither zero.
fn two_non_zero(s: &str) -> bool {
    let toks: Vec<&str> = s.split(lwsp).filter(|t| !t.is_empty()).collect();
    toks.len() == 2
        && toks
            .iter()
            .all(|t| digits(t) && t.bytes().any(|b| b != b'0'))
}

fn positive(s: &str) -> bool {
    digits(s) && s.bytes().any(|b| b != b'0')
}

/// TTML1 §12.2.2 and TTML2 §14.2.2 ttm:role.
fn roles(toks: &[&str]) -> bool {
    const ROLES: &[&str] = &[
        "action",
        "caption",
        "description",
        "dialog",
        "expletive",
        "kinesic",
        "lyrics",
        "music",
        "narration",
        "quality",
        "sound",
        "source",
        "suppressed",
        "reproduction",
        "thought",
        "title",
        "transcription",
    ];
    !toks.is_empty()
        && toks.iter().all(|t| {
            ROLES.contains(t)
                || t.strip_prefix("x-")
                    .is_some_and(|r| !r.is_empty() && r.chars().all(crate::mxf::ttml::name_char))
        })
}

/// A list of profile designators, bare or inside all( ) (and for
/// processor profiles any( )).
fn designators(s: &str, any_too: bool) -> bool {
    let inner = s
        .strip_prefix("all(")
        .or_else(|| s.strip_prefix("any(").filter(|_| any_too))
        .and_then(|r| r.strip_suffix(')'))
        .unwrap_or(s);
    !inner.trim_matches(lwsp).is_empty() && !inner.contains(['(', ')'])
}

/// Why the value `v` (white space at either end left out) of an attribute
/// an element defines does not have its syntax: the syntax it should have.
/// `None` when it has it, or when its syntax is not checked.
fn value_problem(v2: bool, el: El, ns: Ns, local: &str, v: &str, p: TimeParams) -> Option<String> {
    let toks = || tokens(v).unwrap_or_default();
    let expect = |ok: bool, what: &str| (!ok).then(|| format!("not {what}"));
    let one_of = |values: &[&str]| {
        (!enumerated(v, values)).then(|| format!("not one of {}", values.join(", ")))
    };
    match ns {
        Ns::Xml => match local {
            "space" => one_of(&["default", "preserve"]),
            _ => None,
        },
        Ns::Unq => match (local, el) {
            ("begin" | "end" | "dur" | "clipBegin" | "clipEnd", _) => {
                time_expression(v2, v, p).err()
            }
            ("timeContainer", _) => one_of(&["par", "seq"]),
            ("region" | "agent", _) => expect(ncname(v), "an IDREF"),
            ("style", Font) => one_of(&["normal", "italic", "oblique"]),
            ("style" | "animate", _) => {
                let t = toks();
                expect(!t.is_empty() && t.iter().all(|i| ncname(i)), "IDREFS")
            }
            ("type", Agent) => one_of(&["person", "character", "group", "organization", "other"]),
            ("type", Name) => one_of(&["full", "family", "given", "alias", "other"]),
            ("type", Profile) => one_of(&["processor", "content"]),
            ("value", _) if v2 => one_of(&["optional", "required", "use", "prohibited"]),
            ("value", _) => one_of(&["optional", "required", "use"]),
            ("combine", _) => one_of(&["leastRestrictive", "mostRestrictive", "replace"]),
            ("encoding", _) => one_of(&["base16", "base32", "base32hex", "base64", "base64url"]),
            // xsd:nonNegativeInteger: an optional plus sign.
            ("length", _) => expect(
                digits(v.strip_prefix('+').unwrap_or(v)),
                "a non-negative integer",
            ),
            ("weight", _) => one_of(&["normal", "bold"]),
            ("range", _) => expect(unicode_range(v), "a <unicode-range>"),
            ("calcMode", _) => one_of(&["discrete", "linear", "paced", "spline"]),
            ("fill", _) => one_of(&["freeze", "remove"]),
            ("repeatCount", _) => expect(
                v == "indefinite"
                    || (non_negative_number(v) && v.parse::<f64>().is_ok_and(|c| c > 0.0)),
                "a <repeat-count>",
            ),
            ("keyTimes", _) => expect(
                v.split(';').all(|t| unit_interval(t.trim_matches(lwsp))),
                "<key-times>",
            ),
            ("keySplines", _) => expect(
                v.split(';').all(|c| {
                    let t: Vec<&str> = c.split(lwsp).filter(|x| !x.is_empty()).collect();
                    t.len() == 4 && t.iter().all(|x| unit_interval(x))
                }),
                "<key-splines>",
            ),
            _ => None,
        },
        Ns::Ttm => match local {
            "agent" => {
                let t = toks();
                expect(!t.is_empty() && t.iter().all(|i| ncname(i)), "IDREFS")
            }
            "role" => expect(roles(&toks()), "a ttm:role list"),
            _ => None,
        },
        Ns::Ttp => match local {
            "cellResolution"
            | "frameRateMultiplier"
            | "pixelAspectRatio"
            | "displayAspectRatio" => expect(two_non_zero(v), "two non-zero whole numbers"),
            "frameRate" | "subFrameRate" | "tickRate" => {
                expect(positive(v), "a whole number above zero")
            }
            "clockMode" => one_of(&["local", "gps", "utc"]),
            "dropMode" => one_of(&["dropNTSC", "dropPAL", "nonDrop"]),
            "markerMode" => one_of(&["continuous", "discontinuous"]),
            "timeBase" => one_of(&["media", "smpte", "clock"]),
            "contentProfiles" => expect(designators(v, false), "a list of profile designators"),
            "processorProfiles" => expect(designators(v, true), "a list of profile designators"),
            "contentProfileCombination" | "processorProfileCombination" => {
                one_of(&["leastRestrictive", "mostRestrictive", "replace", "ignore"])
            }
            "inferProcessorProfileMethod" => one_of(&["loose", "strict"]),
            "inferProcessorProfileSource" => one_of(&["combined", "first"]),
            "permitFeatureNarrowing" | "permitFeatureWidening" => {
                one_of(&["true", "false", "1", "0"])
            }
            "validation" => one_of(&["required", "optional", "prohibited"]),
            "validationAction" => one_of(&["abort", "warn", "ignore"]),
            _ => None,
        },
        Ns::Tta => match local {
            "gain" | "pan" => expect(number(v), "a <number>"),
            "pitch" => expect(
                percentage(v)
                    || number(v)
                    || v.strip_suffix("hz")
                        .or_else(|| v.strip_suffix("st"))
                        .is_some_and(number),
                "a <pitch>",
            ),
            "speak" => one_of(&["none", "normal", "fast", "slow"]),
            _ => None,
        },
        Ns::Tts => style_problem(v2, local, v),
        Ns::TtOther | Ns::Foreign => None,
    }
}

/// [`value_problem`] for a TT Style or TT Parameter attribute of TTML
/// 1.0: the TTML1 syntax, but for tts:fontFamily ([`families10`]) and the
/// white space between the tokens of a value ([`joined10`]).
fn value_problem10(el: El, ns: Ns, local: &str, v: &str, p: TimeParams) -> Option<String> {
    if ns == Ns::Tts && local == "fontFamily" {
        return (!families10(v)).then(|| "not a list of font families".to_string());
    }
    value_problem(false, el, ns, local, &joined10(v), p)
}

/// [`value_problem`] for a TT Style attribute.
fn style_problem(v2: bool, local: &str, v: &str) -> Option<String> {
    let toks = tokens(v).unwrap_or_default();
    let len = |s: &str| length(v2, s);
    let expect = |ok: bool, what: &str| (!ok).then(|| format!("not {what}"));
    let one_of = |values: &[&str]| {
        (!enumerated(v, values)).then(|| format!("not one of {}", values.join(", ")))
    };
    if !v2 {
        return match local {
            "backgroundColor" | "color" => expect(color(v), "a <color>"),
            "direction" => one_of(&["ltr", "rtl"]),
            "display" => one_of(&["auto", "none"]),
            "displayAlign" => one_of(&["before", "center", "after"]),
            "extent" | "origin" => expect(
                v == "auto" || (toks.len() == 2 && toks.iter().all(|t| len(t))),
                "auto or two <length>s",
            ),
            "fontFamily" => expect(families(false, v), "a list of font families"),
            "fontSize" => expect(
                matches!(toks.len(), 1 | 2) && toks.iter().all(|t| len(t)),
                "one or two <length>s",
            ),
            "fontStyle" => one_of(&["normal", "italic", "oblique"]),
            "fontWeight" => one_of(&["normal", "bold"]),
            "lineHeight" => expect(v == "normal" || len(v), "normal or a <length>"),
            "opacity" => expect(float(v), "an <alpha>"),
            "overflow" => one_of(&["visible", "hidden"]),
            "padding" => expect(
                (1..=4).contains(&toks.len()) && toks.iter().all(|t| len(t)),
                "one to four <length>s",
            ),
            "showBackground" => one_of(&["always", "whenActive"]),
            "textAlign" => one_of(&["left", "center", "right", "start", "end"]),
            "textDecoration" => expect(
                v == "none"
                    || any_order(
                        &toks,
                        &[
                            &["underline", "noUnderline"],
                            &["lineThrough", "noLineThrough"],
                            &["overline", "noOverline"],
                        ],
                    ),
                "a <textDecoration>",
            ),
            "textOutline" => expect(v == "none" || outline(false, &toks), "a <textOutline>"),
            "unicodeBidi" => one_of(&["normal", "embed", "bidiOverride"]),
            "visibility" => one_of(&["visible", "hidden"]),
            "wrapOption" => one_of(&["wrap", "noWrap"]),
            "writingMode" => one_of(&["lrtb", "rltb", "tbrl", "tblr", "lr", "rl", "tb"]),
            "zIndex" => expect(v == "auto" || integer(v), "auto or an <integer>"),
            _ => None,
        };
    }
    match local {
        "backgroundClip" | "backgroundOrigin" => one_of(&["border", "content", "padding"]),
        "backgroundColor" | "color" => expect(color(v), "a <color>"),
        "backgroundExtent" | "extent" => expect(
            matches!(v, "auto" | "contain" | "cover")
                || (toks.len() == 2 && toks.iter().all(|t| measure(t))),
            "an <extent>",
        ),
        "backgroundImage" => expect(!v.is_empty(), "none or an <image>"),
        "backgroundPosition" | "position" => expect(position(&toks), "a <position>"),
        "backgroundRepeat" => one_of(&["repeat", "repeatX", "repeatY", "noRepeat"]),
        "border" => expect(border(&toks), "a <border>"),
        "bpd" | "ipd" => expect(measure(v), "a <measure>"),
        "direction" => one_of(&["ltr", "rtl"]),
        "disparity" => expect(len(v), "a <length>"),
        "display" => one_of(&["auto", "none", "inlineBlock"]),
        "displayAlign" => one_of(&["before", "center", "after", "justify"]),
        "fontFamily" => expect(families(true, v), "<font-families>"),
        "fontKerning" => one_of(&["none", "normal"]),
        "fontSelectionStrategy" => one_of(&["auto", "character"]),
        "fontShear" | "lineShear" | "shear" => expect(percentage(v), "a <percentage>"),
        "fontSize" => expect(
            matches!(toks.len(), 1 | 2) && toks.iter().all(|t| len(t)),
            "a <font-size>",
        ),
        "fontStyle" => one_of(&["normal", "italic", "oblique"]),
        "fontVariant" => expect(
            v == "normal" || any_order(&toks, &[&["super", "sub"], &["full", "half"], &["ruby"]]),
            "a <font-variant>",
        ),
        "fontWeight" => one_of(&["normal", "bold"]),
        "letterSpacing" | "lineHeight" => expect(v == "normal" || len(v), "normal or a <length>"),
        "luminanceGain" => expect(non_negative_number(v), "a <non-negative-number>"),
        "opacity" => expect(float(v), "an <alpha>"),
        "origin" => expect(
            v == "auto" || (toks.len() == 2 && toks.iter().all(|t| len(t))),
            "an <origin>",
        ),
        "overflow" => one_of(&["visible", "hidden"]),
        "padding" => expect(
            (1..=4).contains(&toks.len()) && toks.iter().all(|t| len(t)),
            "a <padding>",
        ),
        "ruby" => one_of(&[
            "none",
            "container",
            "base",
            "baseContainer",
            "text",
            "textContainer",
            "delimiter",
        ]),
        "rubyAlign" => one_of(&[
            "start",
            "center",
            "end",
            "spaceAround",
            "spaceBetween",
            "withBase",
        ]),
        "rubyPosition" => one_of(&["before", "after", "outside"]),
        "rubyReserve" => expect(
            v == "none"
                || match toks.as_slice() {
                    [a] => matches!(*a, "both" | "before" | "after" | "outside"),
                    [a, b] => matches!(*a, "both" | "before" | "after" | "outside") && len(b),
                    _ => false,
                },
            "a <ruby-reserve>",
        ),
        "showBackground" => one_of(&["always", "whenActive"]),
        "textAlign" => one_of(&["left", "center", "right", "start", "end", "justify"]),
        "textCombine" => one_of(&["none", "all"]),
        "textDecoration" => expect(
            v == "none"
                || any_order(
                    &toks,
                    &[
                        &["underline", "noUnderline"],
                        &["lineThrough", "noLineThrough"],
                        &["overline", "noOverline"],
                    ],
                ),
            "a <text-decoration>",
        ),
        "textEmphasis" => expect(
            quoted_tokens(v).is_some_and(|t| text_emphasis(&t)),
            "a <text-emphasis>",
        ),
        "textOrientation" => one_of(&["mixed", "sideways", "upright"]),
        "textOutline" => expect(v == "none" || outline(true, &toks), "a <text-outline>"),
        "textShadow" => expect(
            v == "none" || commas(v).into_iter().all(|s| shadow(s.trim_matches(lwsp))),
            "a <text-shadow>",
        ),
        "unicodeBidi" => one_of(&["normal", "embed", "bidiOverride", "isolate"]),
        "visibility" => one_of(&["visible", "hidden"]),
        "wrapOption" => one_of(&["wrap", "noWrap"]),
        "writingMode" => one_of(&["lrtb", "rltb", "tbrl", "tblr", "lr", "rl", "tb"]),
        "zIndex" => expect(v == "auto" || integer(v), "auto or an <integer>"),
        _ => None,
    }
}

/// <color>? <length> <length>? of tts:textOutline.
fn outline(v2: bool, toks: &[&str]) -> bool {
    let lens = match toks.first() {
        Some(c) if color(c) => &toks[1..],
        _ => toks,
    };
    matches!(lens.len(), 1 | 2) && lens.iter().all(|l| length(v2, l))
}

// ── The scan ──

/// What each finding is about; one per rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Namespace,
    NotAllowed,
    ContentModel,
    Missing,
    Value,
    Id,
    Reference,
}

impl Kind {
    /// The rule under IMSC (TTML1 Second Edition, TTML2).
    fn imsc_rule(self) -> &'static Rule<Imsc1Edition> {
        match self {
            Kind::Namespace => &imsc1::TtmlNamespaceError,
            Kind::NotAllowed => &imsc1::TtmlAttributeNotAllowed,
            Kind::ContentModel => &imsc1::TtmlContentModelViolation,
            Kind::Missing => &imsc1::TtmlAttributeMissing,
            Kind::Value => &imsc1::TtmlAttributeValueInvalid,
            Kind::Id => &imsc1::TtmlIdInvalid,
            Kind::Reference => &imsc1::TtmlReferenceInvalid,
        }
    }

    /// The rule under SMPTE-TT (TTML 1.0).
    fn smpte_tt_rule(self) -> &'static Rule<St2052_1Edition> {
        match self {
            Kind::Namespace => &st2052_1::TtmlNamespaceError,
            Kind::NotAllowed => &st2052_1::TtmlAttributeNotAllowed,
            Kind::ContentModel => &st2052_1::TtmlContentModelViolation,
            Kind::Missing => &st2052_1::TtmlAttributeMissing,
            Kind::Value => &st2052_1::TtmlAttributeValueInvalid,
            Kind::Id => &st2052_1::TtmlIdInvalid,
            Kind::Reference => &st2052_1::TtmlReferenceInvalid,
        }
    }

    fn message(self, v2: bool, v10: bool) -> &'static str {
        match (self, v2) {
            (Kind::Namespace, _) => {
                "The timed text document breaks the rules of XML namespaces: a prefix not declared, a malformed name, or a repeated attribute."
            }
            (Kind::NotAllowed, _) if v10 => {
                "The timed text document puts TTML attributes on elements TTML 1.0 does not define them for."
            }
            (Kind::NotAllowed, _) => {
                "The timed text document puts TTML attributes on elements TTML1 does not define them for."
            }
            (Kind::ContentModel, false) if v10 => {
                "TTML 1.0 elements of the timed text document hold elements or text TTML 1.0 does not allow there, or in the wrong order."
            }
            (Kind::ContentModel, false) => {
                "TTML1 elements of the timed text document hold elements or text TTML1 does not allow there, or in the wrong order."
            }
            (Kind::ContentModel, true) => {
                "TTML2 elements of the timed text document hold elements or text TTML2 does not allow there, or in the wrong order."
            }
            (Kind::Missing, _) => {
                "Elements of the timed text document lack an attribute TTML requires."
            }
            (Kind::Value, _) => {
                "Attribute values of the timed text document do not have the syntax TTML gives them."
            }
            (Kind::Id, _) => {
                "xml:id values of the timed text document are not valid identifiers or are used more than once."
            }
            (Kind::Reference, _) => {
                "References in the timed text document (style, region, agent or animate) name no element, or one of the wrong kind."
            }
        }
    }
}

/// An element as the reader meets it.
pub struct VElement<'a> {
    /// The qualified name as written.
    pub qname: &'a str,
    /// The namespace (empty for none); `None` when its prefix is not
    /// declared.
    pub ns: Option<&'a str>,
    pub local: &'a str,
}

/// An attribute as the reader meets it.
pub struct VAttr<'a> {
    pub qname: &'a str,
    /// The namespace (empty for none); `None` when its prefix is not
    /// declared.
    pub ns: Option<&'a str>,
    pub local: &'a str,
    /// The normalized value; `None` when it is not known (a reference to
    /// an entity the document does not declare in its internal subset).
    pub value: Option<&'a str>,
}

/// What is kept of each open element.
#[derive(Debug)]
struct Frame {
    /// The element, `None` when it is pruned (not of the vocabulary, or
    /// inside one that is).
    el: Option<El>,
    at: usize,
    label: String,
    /// The term of the content model reached, and how many children it
    /// has taken.
    part: usize,
    taken: u32,
    /// Text that shows was met and reported.
    text: bool,
    text_reported: bool,
    /// Element children seen of each kind the end-tag checks read.
    features: bool,
    profiles: bool,
    chunks: bool,
    sources: bool,
    metadata: bool,
    items: bool,
}

/// What the references need to know of an element with an xml:id.
#[derive(Debug, Clone, Copy)]
struct Target {
    el: El,
    /// A style with a styling ancestor; a region with a layout ancestor;
    /// a significant ttm:agent; an animate or set with an animation
    /// ancestor.
    fits: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RefKind {
    Style,
    Region,
    Agent,
    Animate,
}

#[derive(Debug)]
struct Ref {
    at: usize,
    kind: RefKind,
    id: String,
    /// The element and attribute, as shown.
    what: String,
    /// The xml:id of the style element (with a styling ancestor) whose
    /// style attribute this is, for loops.
    from_style: Option<String>,
}

/// The TTML validity checks over one document (see the module
/// documentation).
#[derive(Debug)]
pub struct Validity {
    v2: bool,
    /// TTML 1.0 (SMPTE-TT), read with the TTML1 tables but for the
    /// differences the module documentation lists.
    v10: bool,
    found: std::collections::BTreeMap<Kind, Places>,
    stack: Vec<Frame>,
    /// Open ancestors of these kinds.
    in_styling: usize,
    in_layout: usize,
    in_animation: usize,
    params: TimeParams,
    ids: HashMap<String, Target>,
    ids_full: bool,
    refs: Vec<Ref>,
    refs_full: bool,
    roots: usize,
}

impl Validity {
    /// The checks of the TTML edition IMSC `ed` cites.
    pub fn new(ed: Imsc1Edition) -> Self {
        Self::with(ed == Imsc1Edition::V1_1, false)
    }

    /// The checks of TTML 1.0, for a SMPTE-TT document (ST 2052-1:2010).
    pub fn ttml10() -> Self {
        Self::with(false, true)
    }

    fn with(v2: bool, v10: bool) -> Self {
        Validity {
            v2,
            v10,
            found: Default::default(),
            stack: Vec::new(),
            in_styling: 0,
            in_layout: 0,
            in_animation: 0,
            params: TimeParams::default(),
            ids: HashMap::new(),
            ids_full: false,
            refs: Vec::new(),
            refs_full: false,
            roots: 0,
        }
    }

    fn add(&mut self, kind: Kind, at: usize, what: impl FnOnce() -> String) {
        self.found.entry(kind).or_default().add(at, what);
    }

    /// Namespaces in XML, on every element and its attributes.
    fn namespaces(&mut self, at: usize, e: &VElement, attrs: &[VAttr]) {
        let not_qname = |q: &str| {
            let colons = q.matches(':').count();
            colons > 1 || (colons == 1 && (q.starts_with(':') || q.ends_with(':')))
        };
        if not_qname(e.qname) {
            self.add(Kind::Namespace, at, || {
                format!(
                    "<{}>: the element name is not a qualified name",
                    clip(e.qname)
                )
            });
        } else if e.qname.starts_with("xmlns:") {
            self.add(Kind::Namespace, at, || {
                format!("<{}>: an element name with the prefix xmlns", clip(e.qname))
            });
        } else if e.ns.is_none() {
            let prefix = e.qname.split(':').next().unwrap_or_default().to_string();
            self.add(Kind::Namespace, at, || {
                format!("<{}>: the prefix {prefix} is not declared", clip(e.qname))
            });
        }
        let mut seen: HashSet<(&str, &str)> = HashSet::new();
        let mut dup: Option<&str> = None;
        for a in attrs {
            if not_qname(a.qname) {
                let q = a.qname.to_string();
                self.add(Kind::Namespace, at, || {
                    format!("<{}> {}: not a qualified name", clip(e.qname), clip(&q))
                });
                continue;
            }
            if let Some(p) = a.qname.strip_prefix("xmlns:") {
                if a.value == Some("") {
                    let p = p.to_string();
                    self.add(Kind::Namespace, at, || {
                        format!(
                            "<{}> xmlns:{p}=\"\": a prefix declaration with an empty namespace name",
                            clip(e.qname)
                        )
                    });
                }
                continue;
            }
            if a.qname == "xmlns" {
                continue;
            }
            match a.ns {
                None => {
                    let q = a.qname.to_string();
                    let prefix = q.split(':').next().unwrap_or_default().to_string();
                    self.add(Kind::Namespace, at, || {
                        format!(
                            "<{}> {}: the prefix {prefix} is not declared",
                            clip(e.qname),
                            clip(&q)
                        )
                    });
                }
                Some(ns) if !ns.is_empty() && !seen.insert((ns, a.local)) && dup.is_none() => {
                    dup = Some(a.qname);
                }
                _ => {}
            }
        }
        if let Some(q) = dup {
            let q = q.to_string();
            self.add(Kind::Namespace, at, || {
                format!(
                    "<{}> {}: a second attribute with the same namespace and local name",
                    clip(e.qname),
                    clip(&q)
                )
            });
        }
    }

    /// An element starts at byte offset `at`; `empty` when it has no
    /// content (`<x/>`).
    pub fn start(&mut self, at: usize, e: &VElement, attrs: &[VAttr], empty: bool) {
        self.namespaces(at, e, attrs);
        let v2 = self.v2;
        let root = self.stack.is_empty();
        let parent_pruned = self.stack.last().is_some_and(|f| f.el.is_none());
        let el = if parent_pruned {
            None
        } else {
            e.ns.and_then(|ns| element(v2, ns, e.local))
        };
        let id = attrs
            .iter()
            .find(|a| a.ns == Some(XML_NS) && a.local == "id")
            .and_then(|a| a.value)
            .map(|v| v.trim_matches(lwsp));
        let label = match id {
            Some(id) => format!("<{} xml:id=\"{}\">", clip(e.qname), clip(id)),
            None => format!("<{}>", clip(e.qname)),
        };
        if root {
            self.roots += 1;
        }
        // TTML1 §4.1 / TTML2 §4.1: the document element is tt.
        let el = if root && el != Some(Tt) {
            let l = label.clone();
            self.add(Kind::ContentModel, at, || {
                format!("{l}: the document element is not tt")
            });
            None
        } else {
            el
        };
        // The content model of the parent.
        let mut problem = None;
        if let (Some(child), Some(parent)) = (el, self.stack.last_mut()) {
            if let Some(pel) = parent.el {
                problem = step(v2, pel, parent, child).map(|p| (p, parent.label.clone()));
            }
        }
        if let Some((problem, pl)) = problem {
            let cl = label.clone();
            self.add(Kind::ContentModel, at, || format!("{cl} {problem} {pl}"));
        }
        let Some(el) = el else {
            self.push(None, at, label, empty);
            return;
        };
        let parent_el = self.stack.last().and_then(|f| f.el);
        let grand_el = self
            .stack
            .len()
            .checked_sub(2)
            .and_then(|i| self.stack.get(i))
            .and_then(|f| f.el);
        if el == Tt {
            for a in attrs {
                if let (Some(TTP_NS), Some(v)) = (a.ns, a.value) {
                    let v = v.trim_matches(lwsp);
                    match a.local {
                        "frameRate" if positive(v) => self.params.frame_rate = v.parse().ok(),
                        "subFrameRate" if positive(v) => {
                            self.params.sub_frame_rate = v.parse().ok()
                        }
                        _ => {}
                    }
                }
            }
        }
        // Attributes.
        let mut style_attrs = 0usize;
        for a in attrs {
            if a.qname == "xmlns" || a.qname.starts_with("xmlns:") {
                continue;
            }
            let Some(ns) = a.ns else { continue };
            let class = ns_class(v2, ns);
            if matches!(class, Ns::Tts | Ns::Tta) && el == Set {
                style_attrs += 1;
            }
            if !v2 && !accepts_v1(el, class, a.local) {
                let (l, q) = (label.clone(), a.qname.to_string());
                let val = clip(a.value.unwrap_or("…"));
                self.add(Kind::NotAllowed, at, || {
                    format!("{l} {}=\"{val}\"", clip(&q))
                });
                continue;
            }
            // An attribute the edition does not define (of a namespace the
            // element takes) is not checked.
            if !allows(v2, el, class, a.local) {
                continue;
            }
            // A value not known is not checked.
            let Some(raw) = a.value else { continue };
            let v = raw.trim_matches(lwsp);
            // TTML2 §13.1.3, §13.1.1: set and animate values are
            // <animation-value>s, not read here.
            let animated = v2 && matches!(el, Set | Animate) && matches!(class, Ns::Tts | Ns::Tta);
            if class == Ns::Xml && a.local == "id" {
                self.id(at, el, v, &label, parent_el, grand_el);
            } else if !animated {
                let problem = if self.v10 && matches!(class, Ns::Tts | Ns::Ttp) {
                    value_problem10(el, class, a.local, v, self.params)
                } else {
                    value_problem(v2, el, class, a.local, v, self.params)
                };
                if let Some(problem) = problem {
                    let (l, q, val) = (label.clone(), a.qname.to_string(), clip(raw));
                    self.add(Kind::Value, at, || {
                        format!("{l} {}=\"{val}\": {problem}", clip(&q))
                    });
                    continue;
                }
            }
            // References.
            let kind = match (class, a.local, el) {
                (Ns::Unq, "style", Font) => None,
                (Ns::Unq, "style", _) => Some(RefKind::Style),
                (Ns::Unq, "region", _) => Some(RefKind::Region),
                (Ns::Unq, "agent", Actor) | (Ns::Ttm, "agent", _) => Some(RefKind::Agent),
                (Ns::Unq, "animate", _) => Some(RefKind::Animate),
                _ => None,
            };
            if let Some(kind) = kind {
                let from_style = (el == Style && self.in_styling > 0)
                    .then(|| id.map(str::to_string))
                    .flatten();
                let what = format!("{label} {}=\"{}\"", clip(a.qname), clip(raw));
                // TTML2 §13.2.1: an IDREF at most once in animate.
                let mut seen: HashSet<&str> = HashSet::new();
                for r in v.split(lwsp).filter(|r| !r.is_empty()) {
                    if kind == RefKind::Animate && !seen.insert(r) {
                        let w = what.clone();
                        self.add(Kind::Reference, at, || format!("{w}: {r} more than once"));
                    }
                    if self.refs.len() >= MAX_REFS {
                        self.refs_full = true;
                        break;
                    }
                    self.refs.push(Ref {
                        at,
                        kind,
                        id: r.to_string(),
                        what: what.clone(),
                        from_style: from_style.clone(),
                    });
                }
            }
        }
        // Required attributes.
        let has =
            |ns: &str, local: &str| attrs.iter().any(|a| a.ns == Some(ns) && a.local == local);
        let mut missing: Vec<&str> = Vec::new();
        match el {
            // TTML1 §7.1.1, TTML2 §8.1.1.
            Tt if !has(XML_NS, "lang") => missing.push("xml:lang"),
            // TTML1 §12.1.5 and §12.1.6, TTML2 §14.1.3 and §14.1.7.
            Agent | Name if !has("", "type") => missing.push("type"),
            // TTML1 §12.1.7, TTML2 §14.1.2.
            Actor if !has("", "agent") => missing.push("agent"),
            // TTML2 §14.1.6.
            Item if !has("", "name") => missing.push("name"),
            // TTML2 §11.1.2, §13.1.1, §13.1.3: out-of-line region,
            // animate and set elements.
            Region if v2 && parent_el == Some(Layout) && id.is_none() => missing.push("xml:id"),
            Animate | Set if v2 && parent_el == Some(Animation) && id.is_none() => {
                missing.push("xml:id")
            }
            // TTML1 §11.1.1: a single attribute in the TT Style namespace.
            Set if !v2 && style_attrs == 0 => missing.push("a tts: style attribute"),
            _ => {}
        }
        if !v2 && el == Set && style_attrs > 1 {
            let l = label.clone();
            self.add(Kind::NotAllowed, at, || {
                format!("{l}: {style_attrs} tts: style attributes, where TTML1 defines one")
            });
        }
        for m in missing {
            let l = label.clone();
            self.add(Kind::Missing, at, || format!("{l} without {m}"));
        }
        match el {
            Styling => self.in_styling += 1,
            Layout => self.in_layout += 1,
            Animation => self.in_animation += 1,
            _ => {}
        }
        self.push(Some(el), at, label, empty);
    }

    fn push(&mut self, el: Option<El>, at: usize, label: String, empty: bool) {
        self.stack.push(Frame {
            el,
            at,
            label,
            part: 0,
            taken: 0,
            text: false,
            text_reported: false,
            features: false,
            profiles: false,
            chunks: false,
            sources: false,
            metadata: false,
            items: false,
        });
        if empty {
            self.end();
        }
    }

    /// An xml:id of an element of the vocabulary.
    fn id(
        &mut self,
        at: usize,
        el: El,
        v: &str,
        label: &str,
        parent: Option<El>,
        grand: Option<El>,
    ) {
        if !ncname(v) {
            let l = label.to_string();
            self.add(Kind::Id, at, || format!("{l}: the xml:id is not an NCName"));
            return;
        }
        if self.ids.contains_key(v) {
            let l = label.to_string();
            self.add(Kind::Id, at, || {
                format!("{l}: an xml:id an earlier element already has")
            });
            return;
        }
        if self.ids.len() >= MAX_IDS {
            self.ids_full = true;
            return;
        }
        let fits = match el {
            Style => self.in_styling > 0,
            Region => self.in_layout > 0,
            // TTML1 §12.1.5, TTML2 §14.1.3: a child of head, or of a
            // metadata child of head.
            // TTML 1.0 §12.2.1: any ttm:agent of the document.
            Agent => {
                self.v10
                    || parent == Some(Head)
                    || (parent == Some(Metadata) && grand == Some(Head))
            }
            Animate | Set => self.in_animation > 0,
            _ => false,
        };
        self.ids.insert(v.to_string(), Target { el, fits });
    }

    /// Text, a CDATA section or a reference at byte offset `at`; `shows`
    /// when it holds a character that is not XML white space.
    pub fn text(&mut self, at: usize, shows: bool) {
        if !shows {
            return;
        }
        let v2 = self.v2;
        let Some(f) = self.stack.last_mut() else {
            return;
        };
        f.text = true;
        let Some(el) = f.el else {
            return;
        };
        if !allows_text(&content(v2, el)) && !f.text_reported {
            f.text_reported = true;
            let l = f.label.clone();
            self.add(Kind::ContentModel, at, || format!("text in {l}"));
        }
    }

    /// The element last started ends.
    pub fn end(&mut self) {
        let Some(f) = self.stack.pop() else {
            return;
        };
        let Some(el) = f.el else {
            return;
        };
        match el {
            Styling => self.in_styling = self.in_styling.saturating_sub(1),
            Layout => self.in_layout = self.in_layout.saturating_sub(1),
            Animation => self.in_animation = self.in_animation.saturating_sub(1),
            _ => {}
        }
        if !self.v2 {
            return;
        }
        // TTML2 choices the sequence does not say.
        let problem = match el {
            Profile if f.features && f.profiles => {
                Some("holds both ttp:features or ttp:extensions and ttp:profile children")
            }
            Data if f.chunks && f.sources => Some("holds both chunk and source children"),
            Data if (f.chunks || f.sources || f.metadata) && f.text => {
                Some("holds both text and child elements")
            }
            Data if f.metadata && !f.chunks && !f.sources => {
                Some("holds metadata without chunk or source children")
            }
            Item if f.items && f.text => Some("holds both text and ttm:item children"),
            _ => None,
        };
        if let Some(p) = problem {
            let l = f.label.clone();
            self.add(Kind::ContentModel, f.at, || format!("{l} {p}"));
        }
    }

    /// The findings, in a fixed order, as IMSC findings.
    pub fn finish(self) -> Vec<Finding> {
        self.finish_as(Kind::imsc_rule)
    }

    /// The findings of a TTML 1.0 document ([`Validity::ttml10`]), in a
    /// fixed order, as SMPTE-TT findings.
    pub fn finish_smpte_tt(self) -> Vec<Finding<St2052_1Edition>> {
        self.finish_as(Kind::smpte_tt_rule)
    }

    fn finish_as<E: Edition>(mut self, rule: fn(Kind) -> &'static Rule<E>) -> Vec<Finding<E>> {
        self.resolve();
        let (v2, v10) = (self.v2, self.v10);
        self.found
            .into_iter()
            .map(|(kind, p)| Finding {
                rule: rule(kind),
                message: kind.message(v2, v10).to_string(),
                places: p.shown,
                total: p.total,
            })
            .collect()
    }

    /// The references, resolved now that every xml:id is known, and loops
    /// of chained style references.
    fn resolve(&mut self) {
        let refs = std::mem::take(&mut self.refs);
        let mut edges: HashMap<&str, Vec<&str>> = HashMap::new();
        for r in &refs {
            let expected = match r.kind {
                RefKind::Style => (Style, "a style element inside styling"),
                RefKind::Region => (Region, "a region element inside layout"),
                RefKind::Agent if self.v10 => (Agent, "a ttm:agent element"),
                RefKind::Agent => (Agent, "a ttm:agent element in head"),
                RefKind::Animate => (Animate, "an animate or set element inside animation"),
            };
            match self.ids.get(r.id.as_str()) {
                None if self.ids_full => {}
                None => {
                    let (w, id) = (r.what.clone(), r.id.clone());
                    self.add(Kind::Reference, r.at, || {
                        format!("{w}: no element has the xml:id {id}")
                    });
                }
                Some(t) => {
                    let kind_ok = t.el == expected.0 || (r.kind == RefKind::Animate && t.el == Set);
                    if !(kind_ok && t.fits) {
                        let (w, id, el) = (r.what.clone(), r.id.clone(), el_name(t.el));
                        let want = expected.1;
                        self.add(Kind::Reference, r.at, || {
                            format!("{w}: {id} is a {el} element, not {want}")
                        });
                    } else if let (RefKind::Style, Some(from)) = (r.kind, &r.from_style) {
                        edges.entry(from.as_str()).or_default().push(r.id.as_str());
                    }
                }
            }
        }
        // TTML1 §8.4.1.3, TTML2 §10.4.1.3: no loop of chained style
        // references. Depth-first, without recursion.
        let mut state: HashMap<&str, u8> = HashMap::new();
        let mut loops: Vec<String> = Vec::new();
        let mut starts: Vec<&str> = edges.keys().copied().collect();
        starts.sort_unstable();
        for s in starts {
            if state.contains_key(s) {
                continue;
            }
            let mut stack: Vec<(&str, usize)> = vec![(s, 0)];
            state.insert(s, 1);
            while let Some((node, i)) = stack.last_mut() {
                let next = edges.get(*node).and_then(|e| e.get(*i)).copied();
                *i += 1;
                match next {
                    None => {
                        state.insert(node, 2);
                        stack.pop();
                    }
                    Some(n) => match state.get(n) {
                        Some(1) => {
                            if loops.len() < MAX_PLACES {
                                loops.push(n.to_string());
                            }
                        }
                        Some(_) => {}
                        None => {
                            state.insert(n, 1);
                            stack.push((n, 0));
                        }
                    },
                }
            }
        }
        for id in loops {
            if let Some(r) = refs
                .iter()
                .find(|r| r.from_style.as_deref() == Some(id.as_str()))
            {
                let w = r.what.clone();
                self.add(Kind::Reference, r.at, || {
                    format!("{w}: the chain of style references from {id} loops back to it")
                });
            }
        }
    }
}

/// Take `child` into the content model of `parent` (of element `pel`):
/// what is wrong, if anything.
fn step(v2: bool, pel: El, parent: &mut Frame, child: El) -> Option<&'static str> {
    match child {
        Features | Extensions => parent.features = true,
        Profile => parent.profiles = true,
        Chunk => parent.chunks = true,
        Source => parent.sources = true,
        Metadata | Title | Desc | Copyright | Agent => parent.metadata = true,
        Item => {
            parent.metadata = true;
            parent.items = true;
        }
        _ => {}
    }
    match content(v2, pel) {
        Content::Empty | Content::Text => Some("is not allowed in"),
        Content::Any(of) => (!of.contains(&child)).then_some("is not allowed in"),
        Content::Seq(parts, _) => {
            if !parts.iter().any(|p| p.of.contains(&child)) {
                return Some("is not allowed in");
            }
            let mut i = parent.part;
            let mut taken = parent.taken;
            while let Some(p) = parts.get(i) {
                if p.of.contains(&child) {
                    if p.one && taken >= 1 {
                        return Some("comes more than once in");
                    }
                    parent.part = i;
                    parent.taken = taken + 1;
                    return None;
                }
                i += 1;
                taken = 0;
            }
            Some("comes out of order in")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::catalogue::st2067_2::St2067_2Edition::{self, V2013, V2016, V2020};
    use crate::diagnostics::Severity;

    const REGXML: &str = "<ns1:DCTimedTextDescriptor><ns2:NamespaceURI>http://www.w3.org/ns/ttml/profile/imsc1/text</ns2:NamespaceURI></ns1:DCTimedTextDescriptor>";

    /// A document with `head` and `body` inside tt.
    fn ttml(tt_attrs: &str, head: &str, body: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttp="http://www.w3.org/ns/ttml#parameter" xmlns:tts="http://www.w3.org/ns/ttml#styling" xmlns:ttm="http://www.w3.org/ns/ttml#metadata" xmlns:ittm="http://www.w3.org/ns/ttml/profile/imsc1#metadata" xml:lang="en" ttp:frameRate="25" {tt_attrs}>
<head>{head}</head>
<body begin="0s" end="2s">{body}</body>
</tt>"#
        )
    }

    /// The TTML validity findings of a document: code, severity, detail.
    fn found(doc: &str, ed: St2067_2Edition) -> Vec<(String, Severity, String)> {
        crate::mxf::ttml::check_timed_text_document(
            doc.as_bytes(),
            REGXML,
            std::path::Path::new("/tt.mxf"),
            ed,
        )
        .into_iter()
        .filter(|i| i.code.contains("/Ttml"))
        .map(|i| (i.code, i.severity, i.detail.unwrap_or_default()))
        .collect()
    }

    fn codes(doc: &str, ed: St2067_2Edition) -> Vec<String> {
        found(doc, ed).into_iter().map(|f| f.0).collect()
    }

    const STYLED: &str = r#"<styling><style xml:id="s1" tts:color="white"/><style xml:id="s2" style="s1" tts:fontSize="80%"/></styling><layout><region xml:id="r1" tts:origin="10% 80%" tts:extent="80% 10%"><style tts:backgroundColor="black"/></region></layout>"#;

    #[test]
    fn a_valid_document_has_no_findings() {
        let head = format!(
            r#"<metadata><ttm:title>t</ttm:title><ittm:altText>foreign</ittm:altText><ttm:agent xml:id="a1" type="person"><ttm:name type="full">A</ttm:name></ttm:agent></metadata>{STYLED}"#
        );
        let body = r#"<div region="r1"><p style="s2" ttm:agent="a1" begin="00:00:00:10" end="1.5s">x<br/><span tts:fontStyle="italic">y</span> <![CDATA[z]]></p></div>"#;
        for ed in [V2013, V2016, V2020] {
            assert_eq!(
                codes(&ttml("", &head, body), ed),
                Vec::<String>::new(),
                "{ed:?}"
            );
        }
    }

    /// Under 2013 the document is a SMPTE-TT one, checked as TTML 1.0 and
    /// reported under ST 2052-1:2010.
    #[test]
    fn ttml_1_0_under_2013() {
        let d = ttml("", "", "<p>x</p>");
        assert_eq!(
            codes(&d, V2013),
            ["ST2052-1:2010:5.8/TtmlContentModelViolation"]
        );
        let f = found(
            &ttml("", "", r#"<div><p tts:color="red" foo="1">x</p></div>"#),
            V2013,
        );
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].0, "ST2052-1:2010:5.8/TtmlAttributeNotAllowed");
        assert_eq!(f[0].1, Severity::Warning);
        let ns = ttml("", "", r#"<div foo:x="1"><p>x</p></div>"#);
        assert_eq!(codes(&ns, V2013), ["ST2052-1:2010:5.8/TtmlNamespaceError"]);
        let no_type = ttml(
            "",
            r#"<metadata><ttm:agent xml:id="a"/></metadata>"#,
            "<div><p>x</p></div>",
        );
        assert_eq!(
            codes(&no_type, V2013),
            ["ST2052-1:2010:5.8/TtmlAttributeMissing"]
        );
        let twice = ttml("", "", r#"<div xml:id="d"><p xml:id="d">x</p></div>"#);
        assert_eq!(codes(&twice, V2013), ["ST2052-1:2010:5.8/TtmlIdInvalid"]);
    }

    /// The three places TTML 1.0 is written otherwise than the TTML1 Second
    /// Edition tables: tts:fontFamily, white space in a <color>, and agent
    /// references to a ttm:agent that is not significant.
    #[test]
    fn ttml_1_0_differs_from_ttml1() {
        let p = |attrs: &str| ttml("", "", &format!("<div><p {attrs}>x</p></div>"));
        let value =
            |ed| -> Vec<String> { codes(&p(r#"tts:fontFamily="9pt Font, '', serif""#), ed) };
        assert!(value(V2013).is_empty());
        assert_eq!(value(V2016), ["IMSC1:1.0:4/TtmlAttributeValueInvalid"]);
        let rgb = p(r##"tts:color="rgb (1, 2, 3)" tts:backgroundColor="# ff00ff""##);
        assert!(codes(&rgb, V2013).is_empty());
        assert_eq!(
            codes(&rgb, V2016),
            ["IMSC1:1.0:4/TtmlAttributeValueInvalid"]
        );
        for bad in [
            r#"tts:fontFamily="a,,b""#,
            r#"tts:fontFamily="'a""#,
            r#"tts:fontFamily="a 'b'""#,
            r#"tts:color="rgb(1, 2)""#,
            r#"tts:color="redd""#,
        ] {
            assert_eq!(
                codes(&p(bad), V2013),
                ["ST2052-1:2010:5.8/TtmlAttributeValueInvalid"],
                "{bad}"
            );
        }
        // A ttm:agent in the metadata of a div is not significant, but TTML
        // 1.0 asks only for a ttm:agent of the document.
        let agent = ttml(
            "",
            "",
            r#"<div><metadata><ttm:agent xml:id="a2" type="person"/></metadata><p ttm:agent="a2">x</p></div>"#,
        );
        assert!(codes(&agent, V2013).is_empty());
        assert_eq!(codes(&agent, V2016), ["IMSC1:1.0:4/TtmlReferenceInvalid"]);
        let wrong = ttml("", "", r#"<div xml:id="d"><p ttm:agent="d">x</p></div>"#);
        assert_eq!(
            codes(&wrong, V2013),
            ["ST2052-1:2010:5.8/TtmlReferenceInvalid"]
        );
    }

    /// TTML 1.0 §8.2 and §6.2: linear white space may come between the
    /// tokens of any TT Style or TT Parameter value, not only in a <color>.
    /// White space in a timing attribute (not a TT Parameter) is not taken.
    #[test]
    fn ttml_1_0_white_space_between_tokens() {
        let p = |attrs: &str| ttml("", "", &format!("<div><p {attrs}>x</p></div>"));
        for ok in [
            r#"tts:fontSize="10 px""#,
            r#"tts:fontSize="1 c 2c""#,
            r#"tts:lineHeight="125 %""#,
            r#"tts:padding="1 em - 2 px""#,
            r#"tts:extent="80 %  10 %""#,
            r#"tts:origin="10 px 20 px""#,
            r#"tts:textOutline="red 1 px""#,
            r#"tts:color="rgba ( 1 , 2 , 3 , 4 )""#,
            r#"tts:zIndex="- 1""#,
        ] {
            assert!(codes(&p(ok), V2013).is_empty(), "{ok}");
            assert_eq!(
                codes(&p(ok), V2016),
                ["IMSC1:1.0:4/TtmlAttributeValueInvalid"],
                "{ok}"
            );
        }
        let params = ttml(
            r#"ttp:cellResolution=" 32
 15 " ttp:frameRateMultiplier="1000  1001""#,
            "",
            "<div><p>x</p></div>",
        );
        assert!(codes(&params, V2013).is_empty());
        for bad in [
            // Two terms where one is wanted, or a split number.
            r#"tts:fontSize="1 0px""#,
            r#"tts:lineHeight="1 2 %""#,
            r#"tts:fontSize="10 pt""#,
            r#"tts:extent="80%10%""#,
            r#"begin="1 s""#,
        ] {
            assert_eq!(
                codes(&p(bad), V2013),
                ["ST2052-1:2010:5.8/TtmlAttributeValueInvalid"],
                "{bad}"
            );
        }
        let split = ttml(r#"ttp:cellResolution="3 2 15""#, "", "<div><p>x</p></div>");
        assert_eq!(
            codes(&split, V2013),
            ["ST2052-1:2010:5.8/TtmlAttributeValueInvalid"]
        );
    }

    #[test]
    fn joined10_keeps_terms_apart() {
        assert_eq!(joined10("10 px  20 %"), "10px  20%");
        assert_eq!(joined10("# ff00ff"), "#ff00ff");
        assert_eq!(joined10("RGB ( 1 ,2 , 3 )"), "RGB(1,2,3)");
        assert_eq!(joined10("1px - 2px"), "1px -2px");
        assert_eq!(joined10("a-b c"), "a-b c");
        assert_eq!(joined10("10 cyan"), "10 cyan");
        assert_eq!(joined10("lineThrough underline"), "lineThrough underline");
    }

    #[test]
    fn namespaces() {
        // An undeclared prefix, an empty prefix declaration, two attributes
        // with one expanded name.
        let d = ttml(
            r#"xmlns:a="urn:x" xmlns:b="urn:x""#,
            "",
            r#"<div foo:x="1"><p a:y="1" b:y="2" xmlns:c="">x</p><q:e/></div>"#,
        );
        for ed in [V2016, V2020] {
            let f = found(&d, ed);
            assert_eq!(f.len(), 1, "{f:?}");
            assert!(f[0].0.ends_with(":4/TtmlNamespaceError"));
            for what in ["foo:x", "xmlns:c=\"\"", "b:y", "<q:e>"] {
                assert!(f[0].2.contains(what), "{what} {}", f[0].2);
            }
        }
        // A reserved prefix bound wrongly stops the reader: under IMSC it is
        // this rule, under 2013 SMPTE-TT's not-well-formed rule.
        let reserved = ttml(r#"xmlns:xml="urn:x""#, "", "");
        let all = |ed| {
            crate::mxf::ttml::check_timed_text_document(
                reserved.as_bytes(),
                REGXML,
                std::path::Path::new("/tt.mxf"),
                ed,
            )
            .into_iter()
            .map(|i| i.code)
            .collect::<Vec<_>>()
        };
        assert_eq!(all(V2016), ["IMSC1:1.0:4/TtmlNamespaceError"]);
        assert_eq!(all(V2020), ["IMSC1:1.1:4/TtmlNamespaceError"]);
        assert_eq!(
            all(V2013),
            ["ST2067-2:2013:5.4.2/TimedTextDocumentNotWellFormed"]
        );
    }

    #[test]
    fn a_reader_limit_is_a_notice_not_a_finding() {
        let all = |doc: &str, ed| {
            crate::mxf::ttml::check_timed_text_document(
                doc.as_bytes(),
                REGXML,
                std::path::Path::new("/tt.mxf"),
                ed,
            )
        };
        // Far more namespace declarations in scope than the reader keeps.
        let decls: String = (0..5000)
            .map(|i| format!(r#" xmlns:n{i}="urn:n{i}""#))
            .collect();
        let many = ttml(&decls, "", "<div><p>x</p></div>");
        // Deeper than the reader counts.
        let depth = u16::MAX as usize + 1;
        let deep = ttml(
            "",
            "",
            &format!("{}{}", "<div>".repeat(depth), "</div>".repeat(depth)),
        );
        for (doc, what) in [(&many, "namespace declarations"), (&deep, "levels deep")] {
            for ed in [V2013, V2016, V2020] {
                let f = all(doc, ed);
                assert_eq!(f.len(), 1, "{ed:?} {f:#?}");
                assert_eq!(f[0].code, "IMFERNO:Mxf/TimedTextDocumentNotChecked");
                assert_eq!(f[0].severity, Severity::Info);
                let detail = f[0].detail.as_deref().unwrap_or_default();
                assert!(detail.contains(what), "{detail}");
            }
        }
        // A generous number of declarations is read as usual.
        let decls: String = (0..1000)
            .map(|i| format!(r#" xmlns:n{i}="urn:n{i}""#))
            .collect();
        let fine = ttml(&decls, "", "<div><p>x</p></div>");
        for ed in [V2016, V2020] {
            assert!(codes(&fine, ed).is_empty(), "{ed:?}");
            assert!(!all(&fine, ed)
                .iter()
                .any(|i| i.code.contains("NotChecked") || i.code.contains("NotWellFormed")));
        }
        // Each reserved-prefix misuse is a namespace error.
        for attr in [
            r#"xmlns:xml="urn:x""#,
            r#"xmlns:xmlns="urn:x""#,
            r#"xmlns:p="http://www.w3.org/XML/1998/namespace""#,
            r#"xmlns:p="http://www.w3.org/2000/xmlns/""#,
        ] {
            let d = ttml(attr, "", "");
            let f: Vec<_> = all(&d, V2016).into_iter().map(|i| i.code).collect();
            assert_eq!(f, ["IMSC1:1.0:4/TtmlNamespaceError"], "{attr}");
        }
    }

    #[test]
    fn attributes_an_element_does_not_define_are_a_warning_under_ttml1_only() {
        let d = ttml(
            r#"tts:backgroundColor="black" ttp:contentProfiles="http://www.w3.org/ns/ttml/profile/imsc1.1/text""#,
            r#"<styling tts:color="red"><style begin="1s" tts:color="red"/></styling>"#,
            r#"<div><set tts:color="red" tts:opacity="0.5"/><p tts:fooBar="1" tts:color="nonsense">x</p></div>"#,
        );
        let f = found(&d, V2016);
        let not_allowed: Vec<_> = f
            .iter()
            .filter(|x| x.0 == "IMSC1:1.0:4/TtmlAttributeNotAllowed")
            .collect();
        assert_eq!(not_allowed.len(), 1);
        assert_eq!(not_allowed[0].1, Severity::Warning);
        // 4 places: tts:backgroundColor on tt, styling, begin on style,
        // two tts: attributes on set. ttp:contentProfiles on tt and
        // tts:fooBar on p are in a namespace those elements take: silent.
        let detail = &not_allowed[0].2;
        assert!(detail.contains("tts:backgroundColor"), "{detail}");
        assert!(detail.contains("<styling> tts:color"), "{detail}");
        assert!(detail.contains("begin="), "{detail}");
        assert!(detail.contains("2 tts: style attributes"), "{detail}");
        assert!(!detail.contains("contentProfiles"), "{detail}");
        assert!(!detail.contains("fooBar"), "{detail}");
        // The value of tts:color on p is still checked.
        assert!(f
            .iter()
            .any(|x| x.0 == "IMSC1:1.0:4/TtmlAttributeValueInvalid"));
        // TTML2 prunes them; tts:fooBar is pruned too.
        let f2 = codes(&d, V2020);
        assert_eq!(f2, ["IMSC1:1.1:4/TtmlAttributeValueInvalid"]);
    }

    #[test]
    fn ttml1_reports_a_namespace_the_element_does_not_take() {
        // (head, body, reported under TTML1)
        let cases: &[(&str, &str, bool)] = &[
            // Any tts: on the content elements, style, region and set.
            (
                "",
                r#"<div tts:fooBar="1"><p tts:textShadow="x">x<span tts:unknown="1">y</span><br tts:q="1"/></p></div>"#,
                false,
            ),
            (
                r#"<styling><style xml:id="s" tts:fooBar="1"/></styling><layout><region xml:id="r" tts:fooBar="1"/></layout>"#,
                "",
                false,
            ),
            ("", r#"<div><p>x<set tts:fooBar="1"/></p></div>"#, false),
            // tts: on head, styling, layout and metadata.
            (r#"<metadata tts:color="red"/>"#, "", true),
            (r#"<layout tts:color="red"/>"#, "", true),
            // ttp: on anything but tt.
            ("", r#"<div ttp:frameRate="25"><p>x</p></div>"#, true),
            ("", r#"<div ttp:fooBar="1"><p>x</p></div>"#, true),
            // Any ttm: on the content elements and metadata.
            (
                "<metadata ttm:fooBar=\"1\"/>",
                r#"<div ttm:fooBar="1"><p ttm:role="caption">x</p></div>"#,
                false,
            ),
            // ttm: on region: role only.
            (
                r#"<layout><region xml:id="r" ttm:role="caption"/></layout>"#,
                "",
                false,
            ),
            (
                r#"<layout><region xml:id="r" ttm:agent="a"/></layout>"#,
                "",
                true,
            ),
            (
                r#"<layout><region xml:id="r" ttm:fooBar="1"/></layout>"#,
                "",
                true,
            ),
            // ttm: on styling.
            (r#"<styling ttm:role="caption"/>"#, "", true),
            // An unqualified attribute TTML1 does not define.
            ("", r#"<div><p fooBar="1">x</p></div>"#, true),
        ];
        for (head, body, reported) in cases {
            let d = ttml("", head, body);
            let has = codes(&d, V2016)
                .iter()
                .any(|c| c == "IMSC1:1.0:4/TtmlAttributeNotAllowed");
            assert_eq!(has, *reported, "{head} {body}: {:?}", found(&d, V2016));
            assert!(
                !codes(&d, V2020)
                    .iter()
                    .any(|c| c.ends_with("/TtmlAttributeNotAllowed")),
                "{head} {body}"
            );
        }
        // tt takes any ttp: and tts:extent, no other tts:.
        let tt = ttml(r#"ttp:fooBar="1" tts:extent="640px 480px""#, "", "");
        assert!(codes(&tt, V2016).is_empty(), "{:?}", found(&tt, V2016));
        let tt = ttml(r#"tts:color="red""#, "", "");
        assert_eq!(codes(&tt, V2016), ["IMSC1:1.0:4/TtmlAttributeNotAllowed"]);
    }

    #[test]
    fn content_models() {
        let cases: &[(&str, &str, bool, bool)] = &[
            // A p directly in body.
            ("", "<p>x</p>", true, true),
            // Text in a div.
            ("", "<div>x</div>", true, true),
            // White space only is fine.
            ("", "<div> \n <p>x</p> </div>", false, false),
            // layout before styling.
            ("<layout/><styling/>", "", true, true),
            // Two styling elements.
            ("<styling/><styling/>", "", true, true),
            // metadata after the content of a div.
            ("", "<div><p>x</p><metadata/></div>", true, true),
            // A region in a div is TTML2 only.
            ("", "<div><region xml:id=\"i\"/><p>x</p></div>", true, false),
            // A TTML2 element in TTML1 is pruned, not reported.
            ("", "<div><image src=\"a.png\"/></div>", false, false),
            // A foreign element and all it holds are pruned.
            ("", "<div><x:y xmlns:x=\"urn:x\"><p>x</p>text</x:y></div>", false, false),
            // An unknown element of the TT namespace is pruned.
            ("", "<div><bogus><p>x</p></bogus></div>", false, false),
            // ttm:actor before ttm:name.
            ("<metadata><ttm:agent type=\"person\"><ttm:actor agent=\"x\"/><ttm:name type=\"full\">n</ttm:name></ttm:agent></metadata>", "", true, true),
        ];
        for (head, body, v1, v2) in cases {
            let d = ttml("", head, body);
            let has = |ed| {
                codes(&d, ed)
                    .iter()
                    .any(|c| c.ends_with("/TtmlContentModelViolation"))
            };
            assert_eq!(has(V2016), *v1, "1.0 {head} {body}: {:?}", found(&d, V2016));
            assert_eq!(has(V2020), *v2, "1.1 {head} {body}: {:?}", found(&d, V2020));
        }
        // The document element.
        let not_tt = r#"<x xmlns="http://www.w3.org/ns/ttml"><p>y</p></x>"#;
        assert!(codes(not_tt, V2016)
            .iter()
            .any(|c| c == "IMSC1:1.0:4/TtmlContentModelViolation"));
    }

    #[test]
    fn required_attributes() {
        let no_lang = ttml("", "", "").replace(" xml:lang=\"en\"", "");
        assert_eq!(codes(&no_lang, V2016), ["IMSC1:1.0:4/TtmlAttributeMissing"]);
        let agent = ttml(
            "",
            "<metadata><ttm:agent xml:id=\"a\"/><ttm:item>x</ttm:item></metadata>",
            "",
        );
        // ttm:item is TTML2 only: pruned under TTML1.
        let f = found(&agent, V2016);
        assert_eq!(f.len(), 1);
        assert!(f[0].2.contains("<ttm:agent xml:id=\"a\"> without type"));
        let f = found(&agent, V2020);
        assert!(f[0].2.contains("<ttm:item> without name"), "{}", f[0].2);
        // Out-of-line regions need an xml:id under TTML2.
        let region = ttml("", "<layout><region/></layout>", "");
        assert!(codes(&region, V2016).is_empty());
        assert_eq!(codes(&region, V2020), ["IMSC1:1.1:4/TtmlAttributeMissing"]);
        // ttm:actor needs agent in both editions.
        let actor = |a: &str| {
            ttml(
                "",
                &format!(
                    r#"<metadata><ttm:agent xml:id="p" type="person"><ttm:name type="full">n</ttm:name></ttm:agent><ttm:agent xml:id="c" type="character"><ttm:name type="full">m</ttm:name><ttm:actor{a}/></ttm:agent></metadata>"#
                ),
                "",
            )
        };
        for (ed, code) in [
            (V2016, "IMSC1:1.0:4/TtmlAttributeMissing"),
            (V2020, "IMSC1:1.1:4/TtmlAttributeMissing"),
        ] {
            let f = found(&actor(""), ed);
            assert_eq!(f.len(), 1, "{ed:?} {f:?}");
            assert_eq!(f[0].0, code);
            assert!(f[0].2.contains("<ttm:actor> without agent"), "{}", f[0].2);
            assert!(codes(&actor(r#" agent="p""#), ed).is_empty(), "{ed:?}");
        }
    }

    #[test]
    fn attribute_values() {
        let bad: &[(&str, bool, bool)] = &[
            (r#"<p begin="1">x</p>"#, true, true),
            (r#"<p begin="00:00:01:25">x</p>"#, true, true),
            (r#"<p end="00:00:60.5">x</p>"#, true, true),
            (r#"<p begin="00:00:60">x</p>"#, false, false),
            (r#"<p begin="wallclock(2020-01-01)">x</p>"#, true, false),
            (r#"<p tts:fontSize="1rh">x</p>"#, true, false),
            (r#"<p tts:color="rgb(0, 0, 300)">x</p>"#, true, true),
            (r##"<p tts:color="#ABCDEF">x</p>"##, false, false),
            (r#"<p tts:textAlign="justify">x</p>"#, true, false),
            (
                r#"<p tts:textDecoration="underline underline">x</p>"#,
                true,
                true,
            ),
            (
                r#"<p tts:fontFamily="Arial , 'Times New Roman', monospaceSerif">x</p>"#,
                false,
                false,
            ),
            (r#"<p style="a b:c">x</p>"#, true, true),
            (r#"<p ttm:role="caption x-mine">x</p>"#, false, false),
            (r#"<p ttm:role="talking">x</p>"#, true, true),
            (r#"<p timeContainer="parallel">x</p>"#, true, true),
            (r#"<p xml:space="keep">x</p>"#, true, true),
            (r#"<p tts:position="left 10% top 5%">x</p>"#, false, false),
            (
                r#"<p tts:textShadow="1px 1px rgb(1,2,3), 2px 2px 3px">x</p>"#,
                false,
                false,
            ),
            // An empty quoted family: TTML2 only.
            (r#"<p tts:fontFamily="'', serif">x</p>"#, true, false),
            // A quoted emphasis style with white space in it (a TTML2
            // attribute, not checked under TTML1).
            (
                r#"<p tts:textEmphasis="'a b' red after">x</p>"#,
                false,
                false,
            ),
            (r#"<p tts:textEmphasis="'a b' 'c'">x</p>"#, false, true),
            (r#"<p tts:textEmphasis="'a b">x</p>"#, false, true),
        ];
        for (p, v1, v2) in bad {
            let d = ttml("", "", &format!("<div>{p}</div>"));
            let has = |ed| {
                codes(&d, ed)
                    .iter()
                    .any(|c| c.ends_with("/TtmlAttributeValueInvalid"))
            };
            assert_eq!(has(V2016), *v1, "1.0 {p}: {:?}", found(&d, V2016));
            assert_eq!(has(V2020), *v2, "1.1 {p}: {:?}", found(&d, V2020));
        }
        // The length of chunk and data is an xsd:nonNegativeInteger.
        for (len, bad) in [("4", false), ("+4", false), ("-4", true), ("+", true)] {
            let d = ttml(
                "",
                &format!(
                    r#"<resources><data xml:id="d" type="text/plain" encoding="base64" length="{len}"><chunk length="{len}">YWJj</chunk></data></resources>"#
                ),
                "",
            );
            let f = found(&d, V2020);
            let has = f
                .iter()
                .any(|c| c.0.ends_with("/TtmlAttributeValueInvalid"));
            assert_eq!(has, bad, "{len}: {f:?}");
            assert!(
                f.iter()
                    .all(|c| c.0.ends_with("/TtmlAttributeValueInvalid")),
                "{f:?}"
            );
        }
        let params = ttml(
            r#"ttp:tickRate="0" ttp:cellResolution="32 0" ttp:timeBase="Media""#,
            "",
            "",
        );
        let f = found(&params, V2016);
        assert!(
            f[0].2.contains("(and") || f[0].2.matches("ttp:").count() == 3,
            "{}",
            f[0].2
        );
    }

    #[test]
    fn ids_and_references() {
        let head = r#"<metadata><ttm:agent xml:id="ag" type="person"/></metadata><styling><style xml:id="s1" style="s3"/><style xml:id="s2"/><style xml:id="s3" style="s1"/></styling><layout><region xml:id="r1"><style xml:id="rs"/></region></layout>"#;
        let body = r#"<div xml:id="d" region="s2"><p style="rs later" ttm:agent="ag r1" xml:id="1x">x</p><p xml:id="later" region="r1">y</p><p xml:id="d">z</p></div>"#;
        for ed in [V2016, V2020] {
            let f = found(&ttml("", head, body), ed);
            let id = f
                .iter()
                .find(|x| x.0.ends_with(":4/TtmlIdInvalid"))
                .unwrap();
            assert!(
                id.2.contains("xml:id=\"1x\"> the xml:id is not an NCName")
                    || id.2.contains("not an NCName")
            );
            assert!(id.2.contains("earlier element"), "{}", id.2);
            let r = f
                .iter()
                .find(|x| x.0.ends_with("/TtmlReferenceInvalid"))
                .unwrap();
            // region="s2" names a style; style="rs" a style in a region;
            // ttm:agent="r1" a region; "later" (named forward) a p; s1 and
            // s3 loop.
            assert!(
                r.2.contains("s2 is a style element, not a region element"),
                "{}",
                r.2
            );
            assert!(
                r.2.contains("rs is a style element, not a style element inside styling"),
                "{}",
                r.2
            );
            assert!(
                r.2.contains("r1 is a region element, not a ttm:agent"),
                "{}",
                r.2
            );
            assert!(r.2.contains("loops back"), "{}", r.2);
            assert!(r.2.contains("later is a p element"), "{}", r.2);
        }
    }

    #[test]
    fn hostile_documents_stay_bounded() {
        // Deep nesting, many attributes and many references: no panic, at
        // most five places per finding.
        let deep = format!("{}{}", "<div>".repeat(20_000), "</div>".repeat(20_000));
        let f = found(&ttml("", "", &deep), V2020);
        assert!(f.is_empty(), "{f:?}");
        let many: String = (0..5_000)
            .map(|i| format!(r#"<p style="n{i}" xml:id="p" tts:color="no">x</p>"#))
            .collect();
        let f = found(&ttml("", "", &format!("<div>{many}</div>")), V2016);
        for (_, _, detail) in &f {
            assert!(detail.matches("line ").count() <= MAX_PLACES, "{detail}");
        }
        assert_eq!(f.len(), 3);
    }

    #[test]
    fn lengths_and_colours() {
        assert!(length(false, "10px"));
        assert!(length(false, "-1.5em"));
        assert!(length(false, ".5c"));
        assert!(length(false, "80%"));
        assert!(!length(false, "10rw"));
        assert!(length(true, "10rw"));
        assert!(!length(true, "10"));
        assert!(!length(true, "1.px"));
        assert!(color("#ff00ffAA"));
        assert!(color("rgb(1, 2, 255)"));
        assert!(!color("rgb(1,2,256)"));
        assert!(color("Red"));
        assert!(!color("#fff"));
        assert!(float("0.5"));
        assert!(float("1e-3"));
        assert!(!float("half"));
    }

    #[test]
    fn time_expressions() {
        let p = TimeParams {
            frame_rate: Some(25),
            sub_frame_rate: None,
        };
        for ok in [
            "00:00:01.5",
            "00:00:01:24",
            "100:00:00",
            "10f",
            "1.5s",
            "20ms",
        ] {
            assert_eq!(time_expression(false, ok, p), Ok(()), "{ok}");
        }
        for bad in [
            "0:00:01",
            "00:60:00",
            "00:00:61",
            "00:00:01:25",
            "1.s",
            "1",
            "1sec",
            "wallclock(2018-01-01)",
        ] {
            assert!(time_expression(false, bad, p).is_err(), "{bad}");
        }
        assert_eq!(
            time_expression(true, "wallclock( 2018-01-01T10:00 )", p),
            Ok(())
        );
    }

    #[test]
    fn families_and_positions() {
        for v2 in [false, true] {
            assert!(families(v2, "monospaceSansSerif"));
            assert!(families(v2, "\"Times New Roman\", serif"));
            assert!(families(v2, "Arial Unicode MS,proportionalSansSerif"));
            assert!(!families(v2, "3D"));
            assert!(!families(v2, "Arial,"));
        }
        // An empty quoted family: TTML2's <quoted-string> takes it, TTML1
        // Second Edition's <quotedString> wants a character.
        assert!(families(true, "\"\", serif"));
        assert!(families(true, "''"));
        assert!(!families(false, "\"\", serif"));
        assert!(!families(false, "''"));
        assert!(position(&["center"]));
        assert!(position(&["left", "10%", "top", "5px"]));
        assert!(!position(&["top", "left", "right"]));
        assert!(text_emphasis(&["filled", "circle", "red", "after"]));
        assert!(!text_emphasis(&["none", "circle"]));
        // A quoted string may hold white space.
        let t = quoted_tokens(r#""a b" red after"#).unwrap();
        assert_eq!(t, [r#""a b""#, "red", "after"]);
        assert!(text_emphasis(&t));
        assert_eq!(quoted_tokens(r#"'x (y' red"#).unwrap(), ["'x (y'", "red"]);
        assert!(quoted_tokens(r#""open"#).is_none());
        assert!(!text_emphasis(&[r#""a"b""#]));
    }
}
