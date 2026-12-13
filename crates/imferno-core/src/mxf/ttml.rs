//! ST 2067-2 §5.4 rules on the timed text document of a Timed Text Track
//! File, read from its essence element (ST 429-5 wraps the document as one
//! clip-wrapped element; no picture or sound essence is read), together
//! with the Timed Text Descriptor in the header metadata (RegXML):
//!
//! - **§4.3** — the document is UTF-8 (its XML declaration).
//! - **§5.4.3** — the TimedTextResourceID of the head metadata (2013: one
//!   shall be present) equals the descriptor's Resource ID; with a single
//!   language, the root `xml:lang` names it.
//! - **§5.4.5** — each distinct background image URI (and, 2020, image
//!   element src) has an Ancillary
//!   Resource whose AncillaryResourceID is the Type 5 UUID of the URI
//!   (NameSpace_URL) and whose MIME type is image/png; (2013, 2016) no two
//!   image resources share a URI.
//! - **§5.4.6** — each referenced font family that is not generic has an
//!   Ancillary Resource whose AncillaryResourceID is the Type 5 UUID of the
//!   family name (Name Space ID b6cc57a0-87e7-4e75-b1c3-3359f3ae8817).
//!
//! And the IMSC rules on the document (IMSC 1.0 under 2016, 1.1 under
//! 2020; 2013 cites SMPTE-TT): it is well-formed XML (1.0 §4, 1.1 §7.1;
//! 2013 §5.4.2 under ST 2067-2), and when it is not, nothing else of it is
//! read; it declares and uses no entities of its own (1.1 §7.1, should);
//! the images it references are PNG files (1.1 §9.4.5.1) with square
//! pixels (1.0 §8.3, 1.1 §9.3).

use std::cell::OnceCell;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use sha1::Digest;

use crate::catalogue::imsc1;
use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::audio_mca::{extract_all_fields, extract_field};
use crate::mxf::ttml_imsc;
use crate::mxf::ttml_model::{Model, ModelBuilder};
use crate::mxf::ttml_timing;
use crate::mxf::ttml_valid;

const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";
const TTS_NS: &str = "http://www.w3.org/ns/ttml#styling";
/// The SMPTE-TT Extension namespace: ST 2052-1:2010 Table 3, IMSC 1.0 §6.3,
/// IMSC 1.1 §7.3.
const SMPTE_TT_NS: &str = "http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt";
const TT_NS: &str = "http://www.w3.org/ns/ttml";
const TTP_NS: &str = "http://www.w3.org/ns/ttml#parameter";

/// The ttp attributes of the features both IMSC profiles prohibit (IMSC
/// 1.0 §6.11; IMSC 1.1 §6 by not listing them): #clockMode, #dropMode,
/// #markerMode, #pixelAspectRatio, #subFrameRate. ttp:timeBase is read on
/// its own (only "media" is permitted).
const IMSC_PROHIBITED_PARAMETERS: [&str; 5] = [
    "clockMode",
    "dropMode",
    "markerMode",
    "pixelAspectRatio",
    "subFrameRate",
];

/// The metric of a TTML time expression (TTML1 and TTML2 §10.3.1): `f`
/// for a clock time with a frames term or an offset time in frames, `t`
/// for an offset time in ticks, `None` otherwise.
fn time_metric(value: &str) -> Option<char> {
    let v = value.trim();
    if v.matches(':').count() == 3 {
        return Some('f');
    }
    let number_end = v
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(v.len());
    if number_end == 0 {
        return None;
    }
    match &v[number_end..] {
        "f" => Some('f'),
        "t" => Some('t'),
        _ => None,
    }
}

/// Whether a styling attribute value holds a length in px.
fn has_px(value: &str) -> bool {
    value.split_whitespace().any(|t| {
        t.strip_suffix("px").is_some_and(|n| {
            let n = n.trim_start_matches(['+', '-']);
            !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '.')
        })
    })
}

/// RFC 4122 NameSpace_URL.
const NAMESPACE_URL: [u8; 16] = [
    0x6b, 0xa7, 0xb8, 0x11, 0x9d, 0xad, 0x11, 0xd1, 0x80, 0xb4, 0x00, 0xc0, 0x4f, 0xd4, 0x30, 0xc8,
];
/// §5.4.6: the Name Space ID of font resource ids.
const NAMESPACE_FONT: [u8; 16] = [
    0xb6, 0xcc, 0x57, 0xa0, 0x87, 0xe7, 0x4e, 0x75, 0xb1, 0xc3, 0x33, 0x59, 0xf3, 0xae, 0x88, 0x17,
];

/// TTML1 generic font families (§8.2.13): SMPTE-TT (2013) and IMSC1
/// (2016) build on TTML1.
const GENERIC_FAMILIES: &[&str] = &[
    "default",
    "monospace",
    "sansSerif",
    "serif",
    "monospaceSansSerif",
    "monospaceSerif",
    "proportionalSansSerif",
    "proportionalSerif",
];

/// Whether an unquoted family name is generic in the TTML version of the
/// edition: TTML2 (under IMSC1.1, 2020) adds "emoji".
pub(crate) fn is_generic_family(name: &str, spec_ed: St2067_2Edition) -> bool {
    GENERIC_FAMILIES.contains(&name) || (name == "emoji" && spec_ed == St2067_2Edition::V2020)
}

/// The family names of a tts:fontFamily value that are not generic. A
/// quoted name is always a family name, even when it spells a generic one.
fn named_families(value: &str, spec_ed: St2067_2Edition) -> Vec<String> {
    value
        .split(',')
        .filter_map(|f| {
            let f = f.trim();
            let quoted = f.len() >= 2
                && ((f.starts_with('"') && f.ends_with('"'))
                    || (f.starts_with('\'') && f.ends_with('\'')));
            if quoted {
                let inner = f[1..f.len() - 1].trim();
                return (!inner.is_empty()).then(|| inner.to_string());
            }
            (!f.is_empty() && !is_generic_family(f, spec_ed)).then(|| f.to_string())
        })
        .collect()
}

/// The Ancillary Resources of the Timed Text Descriptor: the
/// AncillaryResourceID (bare UUID) and MIME type of each
/// DCTimedTextResourceSubDescriptor, paired within the sub-descriptor.
fn ancillary_resources(regxml: &str) -> Vec<(String, Option<String>)> {
    extract_all_fields(regxml, "DCTimedTextResourceSubDescriptor")
        .iter()
        .filter_map(|sub| {
            let id = extract_field(sub, "AncillaryResourceID")?;
            let mime = extract_field(sub, "MIMEType").map(|m| m.trim().to_string());
            Some((bare_uuid(&id), mime))
        })
        .collect()
}

/// Whether a tag names no particular language: undetermined (`und`), no
/// linguistic content (`zxx`), several languages (`mul`) or uncoded
/// languages (`mis`), the special codes of ISO 639-2 that RFC 5646 keeps.
fn no_particular_language(tag: &str) -> bool {
    let primary = tag.split('-').next().unwrap_or(tag);
    ["und", "zxx", "mul", "mis"]
        .iter()
        .any(|c| primary.eq_ignore_ascii_case(c))
}

/// Whether two language tags have the same primary language subtag.
fn same_primary_language(a: &str, b: &str) -> bool {
    let primary = |t: &str| t.trim().split('-').next().unwrap_or("").to_string();
    primary(a).eq_ignore_ascii_case(&primary(b))
}

/// The RFC 4122 Type 5 UUID of `name` in `namespace`, lower-case hyphenated.
fn type5(namespace: &[u8; 16], name: &str) -> String {
    let mut h = sha1::Sha1::new();
    h.update(namespace);
    h.update(name.as_bytes());
    let d = h.finalize();
    let mut b = [0u8; 16];
    b.copy_from_slice(&d[..16]);
    b[6] = (b[6] & 0x0f) | 0x50;
    b[8] = (b[8] & 0x3f) | 0x80;
    uuid::Uuid::from_bytes(b).hyphenated().to_string()
}

fn bare_uuid(v: &str) -> String {
    let v = v.trim().to_ascii_lowercase();
    v.strip_prefix("urn:uuid:").unwrap_or(&v).to_string()
}

/// Most distinct xml:lang values read from a document.
const MAX_LANGS: usize = 64;

/// What the checks read from the document.
#[derive(Default, Debug)]
struct Document {
    encoding: Option<String>,
    root_lang: Option<String>,
    /// The non-empty xml:lang values of the content structure below the
    /// root: the body, div and p elements (at most [`MAX_LANGS`] distinct
    /// ones). Not the head (titles, descriptions, metadata), and not span:
    /// a phrase in another language within a paragraph is not read as a
    /// language of the essence.
    langs: BTreeSet<String>,
    /// The non-empty xml:lang values of span elements in the body (at
    /// most [`MAX_LANGS`] distinct ones).
    span_langs: BTreeSet<String>,
    /// The effective language (the nearest xml:lang, inherited from the
    /// root; empty when none is given) of each piece of text, and of each
    /// element with `smpte:backgroundImage`, in the body (at most
    /// [`MAX_LANGS`] distinct ones).
    text_langs: BTreeSet<String>,
    resource_ids: Vec<String>,
    /// The image URIs the document references: smpte:backgroundImage
    /// values, and (2020) the src of TTML2 image elements; neither a
    /// fragment nor (src) a data: URL.
    images: BTreeSet<String>,
    fonts: BTreeSet<String>,
    /// Prohibited IMSC parameters found, as `ttp:name="value"`.
    prohibited: BTreeSet<String>,
    /// Time expressions use frames, ticks; lengths use px.
    frames: bool,
    ticks: bool,
    px: bool,
    /// ttp:frameRate, ttp:tickRate and tts:extent on the tt element.
    root_frame_rate: bool,
    root_tick_rate: bool,
    root_extent: bool,
    /// p, span and br elements of the TTML namespace.
    text_elements: usize,
    /// Entity declarations (`<!ENTITY name>`) and references to entities
    /// other than the predefined ones (`&name;`), as written, each once.
    entities: BTreeSet<String>,
    /// The IMSC attribute checks, when the edition cites IMSC.
    imsc: Option<ttml_imsc::Scan>,
    /// The TTML validity checks, when the edition cites IMSC (TTML1 or
    /// TTML2) or SMPTE-TT (TTML 1.0, ST 2067-2:2013).
    valid: Option<ttml_valid::Validity>,
    /// The SMPTE-TT checks, under ST 2067-2:2013.
    smpte: Option<crate::mxf::smpte_tt::Scan>,
}

/// Why a document is not well-formed XML: the byte offset in the
/// document where the reader stopped, and what it found there.
#[derive(Debug, PartialEq)]
struct NotWellFormed {
    at: usize,
    what: String,
    /// The reader stopped at a namespace declaration Namespaces in XML
    /// does not allow (the reserved prefixes xml and xmlns): the document
    /// may be well-formed XML 1.0, but it is not namespace-well-formed.
    namespace: bool,
    /// The reader stopped at one of its own limits (more namespace
    /// declarations in scope than [`MAX_NAMESPACE_BINDINGS`], or elements
    /// nested deeper than it counts): nothing is known to be wrong with
    /// the document, it was just not read.
    limit: bool,
}

/// The most namespace declarations in scope at once that the reader of a
/// timed text document keeps; past it the document is not read (a reader
/// limit, not a finding).
const MAX_NAMESPACE_BINDINGS: usize = 4096;

impl NotWellFormed {
    fn new(at: impl TryInto<usize>, what: impl Into<String>) -> Self {
        NotWellFormed {
            at: at.try_into().unwrap_or(usize::MAX),
            what: what.into(),
            namespace: false,
            limit: false,
        }
    }

    /// `line L, column C` of the offset in `doc` (both from 1; the column
    /// counts characters).
    fn place(&self, doc: &str) -> String {
        let mut at = self.at.min(doc.len());
        while !doc.is_char_boundary(at) {
            at -= 1;
        }
        let before = &doc[..at];
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
        format!("line {line}, column {column}")
    }
}

/// The five entities XML predefines.
const PREDEFINED_ENTITIES: [&str; 5] = ["amp", "lt", "gt", "apos", "quot"];

/// Whether `c` is a character XML 1.0 allows (production [2] Char).
fn xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r') || (c >= ' ' && c != '\u{fffe}' && c != '\u{ffff}')
}

/// Whether `c` is XML white space (production [3] S: space, tab, CR, LF).
fn xml_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

/// Whether `c` can start an XML name (XML 1.0 Fifth Edition, production
/// [4] NameStartChar).
fn name_start_char(c: char) -> bool {
    matches!(c,
        ':' | 'A'..='Z' | '_' | 'a'..='z'
        | '\u{C0}'..='\u{D6}' | '\u{D8}'..='\u{F6}' | '\u{F8}'..='\u{2FF}'
        | '\u{370}'..='\u{37D}' | '\u{37F}'..='\u{1FFF}' | '\u{200C}'..='\u{200D}'
        | '\u{2070}'..='\u{218F}' | '\u{2C00}'..='\u{2FEF}' | '\u{3001}'..='\u{D7FF}'
        | '\u{F900}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}' | '\u{10000}'..='\u{EFFFF}')
}

/// Whether `c` can follow the first character of an XML name (production
/// [4a] NameChar).
pub(crate) fn name_char(c: char) -> bool {
    name_start_char(c)
        || matches!(c,
            '-' | '.' | '0'..='9' | '\u{B7}' | '\u{300}'..='\u{36F}' | '\u{203F}'..='\u{2040}')
}

/// Whether `name` is an XML name (production [5] Name).
pub(crate) fn xml_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(name_start_char) && chars.all(name_char)
}

/// Check the content of an XML declaration (`xml version="1.0" ...`,
/// between `<?` and `?>`) against productions [23] XMLDecl to [32]
/// SDDecl: a version of the form 1.n, then optionally an encoding name and
/// a standalone of yes or no, in that order, each after white space.
fn check_xml_decl(content: &str) -> Result<(), String> {
    const PSEUDO: [&str; 3] = ["version", "encoding", "standalone"];
    let mut rest = content.strip_prefix("xml").unwrap_or(content);
    let mut next = 0;
    loop {
        let after = rest.trim_start_matches(xml_space);
        let spaced = after.len() < rest.len();
        rest = after;
        if rest.is_empty() {
            break;
        }
        let Some(i) = (next..PSEUDO.len()).find(|&i| rest.starts_with(PSEUDO[i])) else {
            return Err(format!(
                "the XML declaration holds '{rest}' where it allows no more"
            ));
        };
        if !spaced {
            return Err(
                "the XML declaration has no white space before its pseudo-attribute".into(),
            );
        }
        if next == 0 && i != 0 {
            return Err("the XML declaration does not start with its version".into());
        }
        rest = rest[PSEUDO[i].len()..].trim_start_matches(xml_space);
        let Some(r) = rest.strip_prefix('=') else {
            return Err(format!(
                "the XML declaration has no '=' after {}",
                PSEUDO[i]
            ));
        };
        rest = r.trim_start_matches(xml_space);
        let quote = match rest.chars().next() {
            Some(q @ ('"' | '\'')) => q,
            _ => {
                return Err(format!(
                    "the {} of the XML declaration is not quoted",
                    PSEUDO[i]
                ))
            }
        };
        let Some((value, r)) = rest[1..].split_once(quote) else {
            return Err(format!(
                "the {} of the XML declaration is not closed",
                PSEUDO[i]
            ));
        };
        rest = r;
        let valid = match i {
            0 => value
                .strip_prefix("1.")
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())),
            1 => {
                let mut c = value.chars();
                c.next().is_some_and(|c| c.is_ascii_alphabetic())
                    && c.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
            }
            _ => matches!(value, "yes" | "no"),
        };
        if !valid {
            return Err(format!(
                "the {} \"{value}\" of the XML declaration is not one XML allows",
                PSEUDO[i]
            ));
        }
        next = i + 1;
    }
    if next == 0 {
        return Err("the XML declaration has no version".into());
    }
    Ok(())
}

/// Check what XML asks of a start or empty-element tag beyond what the
/// reader checks, `content` being what lies between `<` and `>` (or
/// `/>`): the element and attribute names are XML names, and white space
/// separates the attributes (productions [40] STag, [41] Attribute and
/// [44] EmptyElemTag).
fn check_tag(content: &str) -> Result<(), String> {
    let end = content.find(xml_space).unwrap_or(content.len());
    let name = &content[..end];
    if !xml_name(name) {
        return Err(format!("the element name '{name}' is not an XML name"));
    }
    let mut rest = &content[end..];
    loop {
        let after = rest.trim_start_matches(xml_space);
        let spaced = after.len() < rest.len();
        rest = after;
        if rest.is_empty() {
            return Ok(());
        }
        if !spaced {
            return Err(format!(
                "no white space before the attribute '{}' of <{name}>",
                rest.split(['=', ' ', '\t', '\r', '\n'])
                    .next()
                    .unwrap_or(rest)
            ));
        }
        let key_end = rest
            .find(|c: char| c == '=' || xml_space(c))
            .unwrap_or(rest.len());
        let key = &rest[..key_end];
        if !xml_name(key) {
            return Err(format!(
                "the attribute name '{key}' of <{name}> is not an XML name"
            ));
        }
        rest = rest[key_end..].trim_start_matches(xml_space);
        let Some(r) = rest.strip_prefix('=') else {
            return Err(format!("the attribute '{key}' of <{name}> has no value"));
        };
        rest = r.trim_start_matches(xml_space);
        let quote = match rest.chars().next() {
            Some(q @ ('"' | '\'')) => q,
            _ => {
                return Err(format!(
                    "the value of the attribute '{key}' of <{name}> is not quoted"
                ))
            }
        };
        let Some((_, r)) = rest[1..].split_once(quote) else {
            return Err(format!(
                "the value of the attribute '{key}' of <{name}> is not closed"
            ));
        };
        rest = r;
    }
}

/// Check the target of a processing instruction: an XML name, and not
/// `xml` in any case, which XML reserves (production [17] PITarget); an
/// XML declaration anywhere but at the very start is such a target.
fn check_pi_target(target: &str) -> Result<(), String> {
    if target.eq_ignore_ascii_case("xml") {
        Err(format!(
            "a processing instruction or XML declaration named '{target}' that is not at the start of the document"
        ))
    } else if !xml_name(target) {
        Err(format!(
            "the processing instruction target '{target}' is not an XML name"
        ))
    } else {
        Ok(())
    }
}

/// Whether a character reference body (`#38`, `#x26`, without `&` and
/// `;`) names a character XML allows.
fn char_reference(body: &str) -> bool {
    let n = match body.strip_prefix("#x") {
        Some(hex) if !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()) => {
            u32::from_str_radix(hex, 16).ok()
        }
        Some(_) => None,
        None => body
            .strip_prefix('#')
            .filter(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))
            .and_then(|d| d.parse().ok()),
    };
    n.and_then(char::from_u32).is_some_and(xml_char)
}

/// What the document type declaration of a document declares: its
/// general entities, its parameter entities, the parameter entities its
/// internal subset references (`%name;`), and whether entities may be
/// declared where imferno does not read them (an external DTD subset, or
/// a parameter entity reference in the internal subset).
#[derive(Default, Debug)]
struct Doctype {
    general: BTreeSet<String>,
    parameter: BTreeSet<String>,
    parameter_references: BTreeSet<String>,
    external: bool,
}

/// Read the content of a `<!DOCTYPE ...>` (what follows `<!DOCTYPE` and
/// its white space): the root element name, which is checked to be an XML
/// name, an external ID, and the entity declarations and parameter entity
/// references of the internal subset. Comments, processing instructions
/// and quoted literals of the internal subset are skipped, so a
/// declaration inside a comment or an entity value is not taken for one.
fn read_doctype(content: &str) -> Result<Doctype, String> {
    let name_end = content
        .find(|c: char| xml_space(c) || c == '[')
        .unwrap_or(content.len());
    let name = &content[..name_end];
    if !xml_name(name) {
        return Err(format!(
            "the document type declaration names '{name}', which is not an XML name"
        ));
    }
    let mut out = Doctype::default();
    let after_name = content[name_end..].trim_start_matches(xml_space);
    out.external = after_name.starts_with("SYSTEM") || after_name.starts_with("PUBLIC");
    // The internal subset starts at the first '[' outside the literals of
    // the external ID.
    let mut quote: Option<char> = None;
    let open = after_name.char_indices().find_map(|(i, c)| {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if q == c => quote = None,
            (None, '[') => return Some(i + 1),
            _ => {}
        }
        None
    });
    let Some(open) = open else {
        return Ok(out);
    };
    let subset = &after_name[open..];
    let mut i = 0;
    while let Some(c) = subset[i..].chars().next() {
        let rest = &subset[i..];
        if rest.starts_with("<!--") {
            i += rest.find("-->").map_or(rest.len(), |e| e + 3);
        } else if rest.starts_with("<?") {
            i += rest.find("?>").map_or(rest.len(), |e| e + 2);
        } else if c == '"' || c == '\'' {
            i += rest[1..].find(c).map_or(rest.len(), |e| e + 2);
        } else if let Some(decl) = rest.strip_prefix("<!ENTITY") {
            let after = decl.trim_start_matches(xml_space);
            let (parameter, after) = match after.strip_prefix('%') {
                Some(a) => (true, a.trim_start_matches(xml_space)),
                None => (false, after),
            };
            let name_len = after
                .find(|c: char| xml_space(c) || c == '>')
                .unwrap_or(after.len());
            let name = &after[..name_len];
            if !xml_name(name) {
                return Err(format!(
                    "the entity declaration names '{name}', which is not an XML name"
                ));
            }
            if parameter {
                out.parameter.insert(name.to_string());
            } else {
                out.general.insert(name.to_string());
            }
            i = subset.len() - after.len() + name_len;
        } else if c == '%' {
            // A reference to a parameter entity, which may bring in
            // declarations that are not read.
            let end = rest.find(';').unwrap_or(rest.len());
            let name = &rest[1..end];
            if xml_name(name) && out.parameter_references.len() < MAX_LANGS {
                out.parameter_references.insert(format!("%{name};"));
            }
            out.external = true;
            i += 1;
        } else if c == ']' {
            let tail = &rest[1..];
            if !tail.chars().all(xml_space) {
                return Err(format!(
                    "the document type declaration holds '{}' after its internal subset",
                    tail.trim_matches(xml_space)
                ));
            }
            break;
        } else {
            i += c.len_utf8();
        }
    }
    Ok(out)
}

/// Check the references of an attribute value as written (`raw`); see
/// [`entity_reference`].
fn attribute_references(
    raw: &str,
    doctype: &Doctype,
    entities: &mut BTreeSet<String>,
) -> Result<(), String> {
    if raw.contains('<') {
        return Err("an attribute value holds a '<'".into());
    }
    let mut rest = raw;
    while let Some(i) = rest.find('&') {
        let after = &rest[i + 1..];
        let Some(end) = after.find(';') else {
            return Err("an '&' in an attribute value starts no reference".into());
        };
        entity_reference(&after[..end], doctype, entities)?;
        rest = &after[end + 1..];
    }
    Ok(())
}

/// Check one reference `&body;`: a character reference names a character
/// XML allows; a reference to an entity that is not predefined is
/// recorded in `entities`, and is not well-formed when nothing in reach
/// declares it (XML 1.0 §4.1, Entity Declared).
fn entity_reference(
    body: &str,
    doctype: &Doctype,
    entities: &mut BTreeSet<String>,
) -> Result<(), String> {
    if body.starts_with('#') {
        return if char_reference(body) {
            Ok(())
        } else {
            Err(format!(
                "&{body}; is not a reference to a character XML allows"
            ))
        };
    }
    if !xml_name(body) {
        return Err(format!("an '&' starts no reference ('&{body}')"));
    }
    if PREDEFINED_ENTITIES.contains(&body) {
        return Ok(());
    }
    if entities.len() < MAX_LANGS {
        entities.insert(format!("&{body};"));
    }
    if doctype.general.contains(body) || doctype.external {
        Ok(())
    } else {
        Err(format!(
            "&{body}; refers to an entity the document does not declare"
        ))
    }
}

/// Read `doc`, or say why it is not well-formed XML. `scan`, when given,
/// is fed every element and text of the document (the IMSC attribute
/// checks) and returned in [`Document::imsc`].
fn read_document(
    doc: &str,
    spec_ed: St2067_2Edition,
    scan: Option<ttml_imsc::Scan>,
) -> Result<Document, NotWellFormed> {
    read_with(doc, spec_ed, scan, None, true)
}

/// [`read_document`], and the document read into a [`Model`].
fn read_document_and_model<'a>(
    doc: &'a str,
    spec_ed: St2067_2Edition,
    scan: Option<ttml_imsc::Scan>,
) -> Result<(Document, Model<'a>), NotWellFormed> {
    let mut b = ModelBuilder::new(doc);
    let d = read_with(doc, spec_ed, scan, Some(&mut b), false)?;
    Ok((d, b.finish()))
}

/// `doc` read into a [`Model`], with `scan` fed as by [`read_document`];
/// `None` when it is not well-formed XML.
pub(crate) fn read_model<'a>(
    doc: &'a str,
    spec_ed: St2067_2Edition,
    scan: Option<ttml_imsc::Scan>,
) -> Option<(Option<ttml_imsc::Scan>, Model<'a>)> {
    let (mut d, m) = read_document_and_model(doc, spec_ed, scan).ok()?;
    Some((d.imsc.take(), m))
}

/// [`read_document`], each element and text of the document also handed
/// to `model` when given; with `validate`, and an IMSC `scan`, also to the
/// TTML validity checks of its edition ([`Document::valid`]); with
/// `validate` under ST 2067-2:2013, to the TTML 1.0 validity checks and the
/// SMPTE-TT checks ([`Document::smpte`]).
fn read_with<'a>(
    doc: &'a str,
    spec_ed: St2067_2Edition,
    scan: Option<ttml_imsc::Scan>,
    mut model: Option<&mut ModelBuilder<'a>>,
    validate: bool,
) -> Result<Document, NotWellFormed> {
    use quick_xml::events::Event;
    use quick_xml::name::ResolveResult;

    if let Some((at, c)) = doc.char_indices().find(|(_, c)| !xml_char(*c)) {
        return Err(NotWellFormed::new(
            at,
            format!("the character U+{:04X} is not allowed in XML", c as u32),
        ));
    }
    let mut reader = quick_xml::NsReader::from_str(doc);
    reader.config_mut().check_comments = true;
    reader
        .resolver_mut()
        .set_max_namespace_bindings(MAX_NAMESPACE_BINDINGS);
    let smpte_tt = validate && spec_ed == St2067_2Edition::V2013;
    let valid = match &scan {
        Some(s) if validate => Some(ttml_valid::Validity::new(s.edition())),
        _ if smpte_tt => Some(ttml_valid::Validity::ttml10()),
        _ => None,
    };
    let mut out = Document {
        imsc: scan,
        valid,
        smpte: smpte_tt.then(crate::mxf::smpte_tt::Scan::new),
        ..Document::default()
    };
    let mut doctype = Doctype::default();
    let mut doctypes = 0usize;
    let mut roots = 0usize;
    let mut path: Vec<String> = Vec::new();
    // The effective xml:lang of each element of `path`.
    let mut lang_stack: Vec<String> = Vec::new();
    let mut in_resource_id = false;
    let mut text = String::new();
    loop {
        let before = reader.buffer_position();
        let (element_ns, event) = match reader.read_resolved_event() {
            Ok(read) => read,
            Err(quick_xml::Error::Namespace(e)) => {
                use quick_xml::name::NamespaceError as N;
                // At the start tag that declares it.
                let mut why = NotWellFormed::new(before, e.to_string());
                match e {
                    N::InvalidXmlPrefixBind(_)
                    | N::InvalidXmlnsPrefixBind(_)
                    | N::InvalidPrefixForXml(_)
                    | N::InvalidPrefixForXmlns(_) => why.namespace = true,
                    N::TooManyBindings(n) => {
                        why.limit = true;
                        why.what = format!("more than {n} namespace declarations in scope");
                    }
                    N::TooDeeplyNested(n) => {
                        why.limit = true;
                        why.what = format!("elements nested more than {n} levels deep");
                    }
                    N::UnknownPrefix(_) => {}
                }
                return Err(why);
            }
            Err(e) => {
                let what = e.to_string();
                return Err(NotWellFormed::new(reader.error_position(), what));
            }
        };
        let here = |what: &str| NotWellFormed::new(before, what);
        let in_tt = matches!(&element_ns, ResolveResult::Bound(n) if n.as_ref() == TT_NS);
        // The namespace of the element for the validity checks; `None` for
        // a prefix that is not declared.
        let valid_ns: Option<String> = match &element_ns {
            ResolveResult::Bound(n) => Some(n.as_ref().to_owned()),
            ResolveResult::Unbound => Some(String::new()),
            ResolveResult::Unknown(_) => None,
        };
        let model_ns = model.as_mut().map(|m| {
            m.intern(match &element_ns {
                ResolveResult::Bound(n) => n.as_ref(),
                _ => "",
            })
        });
        let element_ns: String = match &element_ns {
            ResolveResult::Bound(n) if out.imsc.is_some() => n.as_ref().to_owned(),
            _ => String::new(),
        };
        match event {
            Event::Decl(d) => {
                // Only the very first thing (after a byte order mark, which
                // the caller strips), so at most once.
                if before != 0 {
                    return Err(here(&check_pi_target("xml").unwrap_err()));
                }
                check_xml_decl(&d).map_err(|w| here(&w))?;
                if let Some(Ok(enc)) = d.encoding() {
                    out.encoding = Some(enc.trim().to_string());
                }
            }
            Event::PI(ref p) => {
                check_pi_target(p.target()).map_err(|w| here(&w))?;
            }
            Event::DocType(ref d) => {
                if roots > 0 {
                    return Err(here("a document type declaration follows the root element"));
                }
                doctypes += 1;
                if doctypes > 1 {
                    return Err(here("a second document type declaration"));
                }
                // The reader takes the keyword in any case; XML has it in
                // capitals, followed by white space.
                let keyword = doc.get(before as usize..).unwrap_or_default();
                if !keyword.starts_with("<!DOCTYPE")
                    || !keyword["<!DOCTYPE".len()..].starts_with(xml_space)
                {
                    return Err(here(
                        "a document type declaration that does not start with '<!DOCTYPE' and white space",
                    ));
                }
                doctype = read_doctype(d).map_err(|w| here(&w))?;
                for name in &doctype.general {
                    out.entities.insert(format!("<!ENTITY {name}>"));
                }
                for name in &doctype.parameter {
                    out.entities.insert(format!("<!ENTITY % {name}>"));
                }
                out.entities
                    .extend(doctype.parameter_references.iter().cloned());
            }
            Event::GeneralRef(ref r) => {
                if path.is_empty() {
                    return Err(here("a reference outside the root element"));
                }
                entity_reference(r, &doctype, &mut out.entities).map_err(|w| here(&w))?;
                if let Some(v) = out.valid.as_mut() {
                    v.text(
                        before as usize,
                        !matches!(r.resolve_char_ref(), Ok(Some(c)) if xml_space(c)),
                    );
                }
                if let Some(s) = out.smpte.as_mut() {
                    match r.resolve_char_ref() {
                        Ok(Some(c)) => s.text(c.encode_utf8(&mut [0; 4])),
                        _ => s.text(quick_xml::escape::resolve_predefined_entity(r).unwrap_or("&")),
                    }
                }
                if let Some(m) = model.as_mut() {
                    let shows = ttml_timing::reference_shows(r);
                    match r.resolve_char_ref() {
                        Ok(Some(c)) => m.text(before as usize, c.encode_utf8(&mut [0; 4]), shows),
                        _ => m.text(
                            before as usize,
                            quick_xml::escape::resolve_predefined_entity(r).unwrap_or_default(),
                            shows,
                        ),
                    }
                }
                // A reference in content stands for a character of text
                // (a character reference to white space does not count).
                if let Some(scan) = out.imsc.as_mut() {
                    if !matches!(r.resolve_char_ref(), Ok(Some(c)) if xml_space(c)) {
                        scan.text();
                    }
                    match r.resolve_char_ref() {
                        Ok(Some(c)) => scan.chars(c.encode_utf8(&mut [0; 4])),
                        _ => {
                            if let Some(c) = quick_xml::escape::resolve_predefined_entity(r) {
                                scan.chars(c);
                            }
                        }
                    }
                }
                if in_resource_id {
                    match r.resolve_char_ref() {
                        Ok(Some(c)) => text.push(c),
                        _ => {
                            if let Some(c) = quick_xml::escape::resolve_predefined_entity(r) {
                                text.push_str(c);
                            }
                        }
                    }
                }
            }
            Event::CData(_) if path.is_empty() => {
                return Err(here("a CDATA section outside the root element"));
            }
            Event::CData(ref c) => {
                if let Some(m) = model.as_mut() {
                    m.text(before as usize, c, ttml_timing::text_shows(c));
                }
                if let Some(v) = out.valid.as_mut() {
                    v.text(
                        before as usize,
                        !AsRef::<str>::as_ref(c).chars().all(xml_space),
                    );
                }
                if let Some(s) = out.smpte.as_mut() {
                    s.text(c.as_ref());
                }
                if let Some(scan) = out.imsc.as_mut() {
                    if !AsRef::<str>::as_ref(c).chars().all(xml_space) {
                        scan.text();
                    }
                    scan.chars(c.as_ref());
                }
            }
            Event::Text(ref t) if path.is_empty() && !t.chars().all(xml_space) => {
                return Err(here("text outside the root element"));
            }
            Event::Text(ref t) if t.contains("]]>") => {
                return Err(here("']]>' in text"));
            }
            Event::Start(ref e) | Event::Empty(ref e) => {
                if path.is_empty() {
                    roots += 1;
                    if roots > 1 {
                        return Err(here("a second root element"));
                    }
                }
                check_tag(e).map_err(|w| here(&w))?;
                let local = e.local_name().as_ref().to_string();
                let is_start = matches!(event, Event::Start(_));
                if let (Some(m), Some(ns)) = (model.as_mut(), model_ns) {
                    m.start(before as usize, ns, e.local_name().as_ref(), !is_start);
                }
                if in_tt && matches!(local.as_str(), "p" | "span" | "br") {
                    out.text_elements += 1;
                }
                let root = path.is_empty();
                let in_body = path.get(1).map(String::as_str) == Some("body")
                    || (path.len() == 1 && local == "body");
                let mut own_lang: Option<String> = None;
                let mut background_image = false;
                // (namespace, local name, value) of each attribute, for the
                // IMSC attribute checks.
                let mut scanned: Vec<(String, String, String)> = Vec::new();
                // (qualified name, namespace or `None` for a prefix not
                // declared, local name, value) of each attribute, for the
                // validity checks.
                let mut checked: Vec<(String, Option<String>, String, Option<String>)> = Vec::new();
                for a in e.attributes() {
                    let a = a.map_err(|err| here(&format!("a malformed attribute: {err}")))?;
                    attribute_references(&a.value, &doctype, &mut out.entities)
                        .map_err(|w| here(&w))?;
                    let (resolved, alocal) = reader.resolver().resolve_attribute(a.key);
                    let undeclared = matches!(resolved, ResolveResult::Unknown(_));
                    let ns = match resolved {
                        ResolveResult::Bound(n) => n.as_ref().to_string(),
                        _ => String::new(),
                    };
                    let alocal = alocal.as_ref().to_string();
                    let normalized = a.normalized_value(quick_xml::XmlVersion::Implicit1_0);
                    if out.valid.is_some() {
                        checked.push((
                            a.key.as_ref().to_string(),
                            (!undeclared).then(|| ns.clone()),
                            alocal.clone(),
                            normalized.as_deref().ok().map(str::to_string),
                        ));
                    }
                    let prefixed = a.key.prefix().is_some();
                    if let Some(m) = model.as_mut() {
                        m.attr(
                            &ns,
                            prefixed,
                            a.key.local_name().as_ref(),
                            &a.value,
                            normalized.as_deref().ok(),
                        );
                    }
                    let Ok(value) = normalized else {
                        continue;
                    };
                    if ns == XML_NS && alocal == "lang" {
                        own_lang = Some(value.trim().to_string());
                    }
                    if out.imsc.is_some() {
                        scanned.push((ns.clone(), alocal.clone(), value.to_string()));
                    }
                    match (ns.as_str(), alocal.as_str()) {
                        (TTP_NS, name) if IMSC_PROHIBITED_PARAMETERS.contains(&name) => {
                            out.prohibited
                                .insert(format!("ttp:{name}=\"{}\"", value.trim()));
                        }
                        (TTP_NS, "timeBase") if value.trim() != "media" => {
                            out.prohibited
                                .insert(format!("ttp:timeBase=\"{}\"", value.trim()));
                        }
                        (TTP_NS, "frameRate") if root => out.root_frame_rate = true,
                        (TTP_NS, "tickRate") if root => out.root_tick_rate = true,
                        ("", "begin" | "end" | "dur") => match time_metric(&value) {
                            Some('f') => out.frames = true,
                            Some('t') => out.ticks = true,
                            _ => {}
                        },
                        (XML_NS, "lang") if path.is_empty() => {
                            out.root_lang = Some(value.trim().to_string());
                        }
                        (XML_NS, "lang")
                            if in_tt
                                && matches!(local.as_str(), "body" | "div" | "p")
                                && path.get(1).map(String::as_str) != Some("head") =>
                        {
                            let v = value.trim();
                            if !v.is_empty() && out.langs.len() < MAX_LANGS {
                                out.langs.insert(v.to_string());
                            }
                        }
                        (XML_NS, "lang") if in_tt && local == "span" && in_body => {
                            let v = value.trim();
                            if !v.is_empty() && out.span_langs.len() < MAX_LANGS {
                                out.span_langs.insert(v.to_string());
                            }
                        }
                        (SMPTE_TT_NS, "backgroundImage") => {
                            background_image = true;
                            let v = value.trim();
                            // A fragment names an image embedded in the document.
                            if !v.is_empty() && !v.starts_with('#') {
                                out.images.insert(v.to_string());
                            }
                        }
                        // The TTML2 image element (IMSC 1.1 §9.4.4), so 2020
                        // only. A fragment names data inside the document, a
                        // data: URL carries the image itself; neither is an
                        // Ancillary Resource.
                        ("", "src")
                            if in_tt && local == "image" && spec_ed == St2067_2Edition::V2020 =>
                        {
                            let v = value.trim();
                            let data_url =
                                v.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("data:"));
                            if !v.is_empty() && !v.starts_with('#') && !data_url {
                                out.images.insert(v.to_string());
                            }
                        }
                        (TTS_NS, "fontFamily") => {
                            out.fonts.extend(named_families(&value, spec_ed));
                        }
                        (TTS_NS, name) => {
                            if root && name == "extent" {
                                out.root_extent = true;
                            }
                            if has_px(&value) {
                                out.px = true;
                            }
                        }
                        _ => {}
                    }
                }
                // An image in the body is content in its effective language.
                if background_image && in_body && out.text_langs.len() < MAX_LANGS {
                    let inherited = lang_stack.last().cloned().unwrap_or_default();
                    out.text_langs.insert(own_lang.clone().unwrap_or(inherited));
                }
                if let Some(scan) = out.imsc.as_mut() {
                    let attrs: Vec<ttml_imsc::Attr> = scanned
                        .iter()
                        .map(|(ns, local, value)| ttml_imsc::Attr { ns, local, value })
                        .collect();
                    scan.start(before as usize, &element_ns, &local, &attrs, !is_start);
                }
                if let Some(v) = out.valid.as_mut() {
                    let attrs: Vec<ttml_valid::VAttr> = checked
                        .iter()
                        .map(|(qname, ns, local, value)| ttml_valid::VAttr {
                            qname,
                            ns: ns.as_deref(),
                            local,
                            value: value.as_deref(),
                        })
                        .collect();
                    let ename = e.name();
                    let el = ttml_valid::VElement {
                        qname: ename.as_ref(),
                        ns: valid_ns.as_deref(),
                        local: &local,
                    };
                    v.start(before as usize, &el, &attrs, !is_start);
                    if let Some(s) = out.smpte.as_mut() {
                        s.start(before as usize, &el, &attrs, !is_start);
                    }
                }
                if is_start {
                    in_resource_id = local == "TimedTextResourceID"
                        && path.len() == 3
                        && path[1] == "head"
                        && path[2] == "metadata";
                    text.clear();
                    path.push(local);
                    let inherited = lang_stack.last().cloned().unwrap_or_default();
                    lang_stack.push(own_lang.unwrap_or(inherited));
                }
            }
            Event::Text(t) => {
                if let Some(m) = model.as_mut() {
                    m.text(before as usize, &t, ttml_timing::text_shows(&t));
                }
                if let Some(v) = out.valid.as_mut() {
                    v.text(
                        before as usize,
                        !AsRef::<str>::as_ref(&t).chars().all(xml_space),
                    );
                }
                if let Some(s) = out.smpte.as_mut() {
                    s.text(&t);
                }
                if in_resource_id {
                    text.push_str(&t);
                }
                if let Some(scan) = out.imsc.as_mut() {
                    if !AsRef::<str>::as_ref(&t).chars().all(xml_space) {
                        scan.text();
                    }
                    scan.chars(&t);
                }
                if path.get(1).map(String::as_str) == Some("body")
                    && !AsRef::<str>::as_ref(&t).trim().is_empty()
                    && out.text_langs.len() < MAX_LANGS
                {
                    out.text_langs
                        .insert(lang_stack.last().cloned().unwrap_or_default());
                }
            }
            Event::End(_) => {
                if let Some(m) = model.as_mut() {
                    m.end();
                }
                if in_resource_id {
                    out.resource_ids.push(text.trim().to_string());
                    in_resource_id = false;
                }
                path.pop();
                lang_stack.pop();
                if let Some(scan) = out.imsc.as_mut() {
                    scan.end();
                }
                if let Some(v) = out.valid.as_mut() {
                    v.end();
                }
                if let Some(s) = out.smpte.as_mut() {
                    s.end();
                }
            }
            Event::Eof => {
                return match (path.last(), roots) {
                    (Some(open), _) => Err(NotWellFormed::new(
                        doc.len(),
                        format!("the document ends before the element <{open}> is closed"),
                    )),
                    (None, 0) => Err(NotWellFormed::new(
                        doc.len(),
                        "the document has no root element",
                    )),
                    (None, _) => Ok(out),
                };
            }
            _ => {}
        }
    }
}

/// Apply the document rules. `doc` is the essence element of the Track
/// File, `regxml` its header metadata.
pub fn check_timed_text_document(
    doc: &[u8],
    regxml: &str,
    path: &Path,
    spec_ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    check_timed_text_document_with_images(doc, regxml, path, spec_ed, &HashMap::new())
}

/// [`check_timed_text_document`], with the width and height in pixels of
/// the image/png Ancillary Resources of the Track File, by
/// AncillaryResourceID ([`ancillary_image_sizes`]), for the Hypothetical
/// Render Model of IMSC; an image whose size is not given counts as
/// taking no time to paint.
pub fn check_timed_text_document_with_images(
    doc: &[u8],
    regxml: &str,
    path: &Path,
    spec_ed: St2067_2Edition,
    image_sizes: &HashMap<String, (u32, u32)>,
) -> Vec<ValidationIssue> {
    if !crate::mxf::timed_text::is_timed_text(regxml) {
        return Vec::new();
    }
    TimedTextDocument::read(doc, regxml, spec_ed)
        .finish(path, image_sizes)
        .1
}

/// The timed text document of a Timed Text Track File, read once for all
/// that is read of it: the images it shows ([`referenced_images`]) and the
/// document rules ([`check_timed_text_document_with_images`]); and its
/// timing model read once, when first needed, for its timing
/// ([`TimedTextDocument::timing`]) and its intermediate synchronic
/// documents.
pub struct TimedTextDocument<'a> {
    /// The header metadata of the Track File that carries the document;
    /// `None` for a document validated on its own
    /// ([`TimedTextDocument::read_standalone`]): the rules that compare it
    /// with the Timed Text Descriptor and its Ancillary Resources do not
    /// run.
    regxml: Option<&'a str>,
    spec_ed: St2067_2Edition,
    /// The IMSC profile the document is checked against: the one the
    /// descriptor names, or the one given for a document on its own.
    profile: Option<ttml_imsc::Profile>,
    /// The document; `None` when it is not UTF-8.
    utf8: Option<&'a str>,
    /// The document read (a byte order mark stripped), with the IMSC
    /// checks of the edition fed; `None` when it is not UTF-8.
    read: Option<Result<Document, NotWellFormed>>,
    /// The timing model of the document (its byte order marks stripped),
    /// read from its text when first asked for, by [`Self::timing`] or
    /// the intermediate synchronic documents. It is read apart, and not in
    /// the reading above, so that its nodes are not held at the same time
    /// as all that reading holds.
    parsed: OnceCell<Result<ttml_timing::Parsed, ttml_timing::NotEvaluated>>,
}

impl<'a> TimedTextDocument<'a> {
    /// Read `doc`, the essence element of the Track File whose header
    /// metadata is `regxml`.
    pub fn read(doc: &'a [u8], regxml: &'a str, spec_ed: St2067_2Edition) -> Self {
        Self::read_with_profile(
            doc,
            Some(regxml),
            spec_ed,
            ttml_imsc::profile(regxml, spec_ed),
        )
    }

    /// Read `doc`, a timed text document on its own (no Track File carries
    /// it), as the document of a Track File of `spec_ed` whose descriptor
    /// names `profile`: the same checks run, except those that need the
    /// descriptor or the Ancillary Resources.
    pub(crate) fn read_standalone(
        doc: &'a [u8],
        spec_ed: St2067_2Edition,
        profile: Option<ttml_imsc::Profile>,
    ) -> Self {
        Self::read_with_profile(doc, None, spec_ed, profile)
    }

    fn read_with_profile(
        doc: &'a [u8],
        regxml: Option<&'a str>,
        spec_ed: St2067_2Edition,
        profile: Option<ttml_imsc::Profile>,
    ) -> Self {
        let utf8 = std::str::from_utf8(doc).ok();
        let read = utf8.map(|t| {
            let text = t.strip_prefix('\u{feff}').unwrap_or(t);
            let scan = imsc1::edition_for(spec_ed).map(|ed| ttml_imsc::Scan::new(ed, profile));
            read_document(text, spec_ed, scan)
        });
        TimedTextDocument {
            regxml,
            spec_ed,
            profile,
            utf8,
            read,
            parsed: OnceCell::new(),
        }
    }

    /// The timing model of the document, its byte order marks stripped,
    /// as the TTML edition `spec_ed` reaches reads it; read once.
    fn parsed<'c>(
        parsed: &'c OnceCell<Result<ttml_timing::Parsed, ttml_timing::NotEvaluated>>,
        all: &str,
        spec_ed: St2067_2Edition,
    ) -> &'c Result<ttml_timing::Parsed, ttml_timing::NotEvaluated> {
        parsed
            .get_or_init(|| ttml_timing::parse_in(all, ttml_timing::Reading::for_edition(spec_ed)))
    }

    /// The timing of the document ([`ttml_timing::timing`] of it, its
    /// byte order marks stripped), or why it is not evaluated.
    pub fn timing(&self) -> Result<ttml_timing::Timing, String> {
        let Some(t) = self.utf8 else {
            return Err("the document is not UTF-8".to_string());
        };
        let all = t.trim_start_matches('\u{feff}');
        Self::parsed(&self.parsed, all, self.spec_ed)
            .as_ref()
            .map(ttml_timing::timing_of)
            .map_err(|e| e.to_string())
    }

    /// The images the document shows and the sizes it gives them, as
    /// [`referenced_images`] gives them, and the issues of
    /// [`check_timed_text_document_with_images`] (none when `regxml` is not
    /// that of a Timed Text Track File).
    pub fn finish(
        self,
        path: &Path,
        image_sizes: &HashMap<String, (u32, u32)>,
    ) -> (Option<DocumentImages>, Vec<ValidationIssue>) {
        let TimedTextDocument {
            regxml,
            spec_ed,
            profile,
            utf8,
            read,
            parsed,
        } = self;
        let mut issues = Vec::new();
        let timed_text = regxml.is_none_or(crate::mxf::timed_text::is_timed_text);
        let on_file = |issue: ValidationIssue| {
            issue.with_location(Location::new().with_file(path.to_path_buf()))
        };
        let file = path.display();
        let imsc = imsc1::edition_for(spec_ed);
        let (Some(t), Some(read)) = (utf8, read) else {
            // §4.3: UTF-8.
            if timed_text {
                issues.push(on_file(
                    ValidationIssue::from_rule(
                        &st2067_2::XmlDocumentNotUtf8,
                        spec_ed,
                        "The timed text document of this track file is not UTF-8.",
                    )
                    .with_detail(format!("MXF {file}: the document is not valid UTF-8")),
                ));
            }
            return (None, issues);
        };
        let text = t.strip_prefix('\u{feff}').unwrap_or(t);
        let mut d = match read {
            Ok(read) => read,
            Err(why) if why.limit => {
                // Not a finding: the reader did not get to the end.
                if timed_text {
                    issues.push(on_file(
                        ValidationIssue::from_rule(
                            &crate::catalogue::imferno::TimedTextDocumentNotChecked,
                            crate::catalogue::imferno::ImfernoEdition::Current,
                            "Skipped the checks of the timed text document of this track file: it passes a limit of imferno's XML reader.",
                        )
                        .with_detail(format!(
                            "MXF {file}: {}: {}; not checked: the well-formedness, TTML and IMSC rules, languages, resource ID, images and fonts of the document",
                            why.place(text),
                            why.what
                        )),
                    ));
                }
                return (None, issues);
            }
            Err(why) => {
                if timed_text {
                    // IMSC 1.0 §4 / 1.1 §7.1; 2013 §5.4.2 (SMPTE-TT).
                    let message = "The timed text document of this track file is not well-formed XML, so the other checks of the document could not run.";
                    let issue = match imsc {
                        // A namespace declaration Namespaces in XML does
                        // not allow stops the reader as well.
                        Some(ed) if why.namespace => ValidationIssue::from_rule(
                            &imsc1::TtmlNamespaceError,
                            ed,
                            "The timed text document declares a reserved XML namespace prefix wrongly, so the other checks of the document could not run.",
                        ),
                        Some(ed) => {
                            ValidationIssue::from_rule(&imsc1::DocumentNotWellFormed, ed, message)
                        }
                        None => ValidationIssue::from_rule(
                            &st2067_2::TimedTextDocumentNotWellFormed,
                            spec_ed,
                            message,
                        ),
                    };
                    issues.push(on_file(issue.with_detail(format!(
                        "MXF {file}: {}: {}; not checked: the languages, resource ID, images, fonts and IMSC parameters of the document",
                        why.place(text),
                        why.what
                    ))));
                }
                return (None, issues);
            }
        };
        // The images the document shows, for the IMSC checks of their
        // files, in the editions that check them.
        let checks_images = imsc_png(spec_ed)
            .or(imsc_phys(spec_ed))
            .or(imsc_size(spec_ed))
            .is_some();
        let ids: BTreeSet<String> = if checks_images {
            d.images
                .iter()
                .map(|uri| type5(&NAMESPACE_URL, uri))
                .collect()
        } else {
            BTreeSet::new()
        };
        // Only the Image Profile gives images sizes to check.
        let sized = imsc_size(spec_ed).is_some() && profile == Some(ttml_imsc::Profile::Image);
        // The timed body, for the intermediate synchronic documents. A
        // document read well-formed holds no byte order mark past the one
        // stripped, so its timing model is the one of [`Self::timing`].
        let all = t.trim_start_matches('\u{feff}');
        let tree = || {
            if text.len() == all.len() {
                Self::parsed(&parsed, all, spec_ed)
                    .as_ref()
                    .map(ttml_timing::tree_of)
                    .map_err(Clone::clone)
            } else {
                ttml_timing::parse_in(text, ttml_timing::Reading::for_edition(spec_ed))
                    .map(|p| ttml_timing::tree_of(&p))
            }
        };
        let found = if timed_text {
            let (found, sizes) =
                document_issues(text, d, &tree, regxml, profile, path, spec_ed, image_sizes);
            issues = found;
            sizes
        } else {
            d.imsc
                .take()
                .map(ttml_imsc::Scan::finish_images)
                .unwrap_or_default()
        };
        let images = checks_images.then(|| DocumentImages {
            ids,
            sizes: if sized {
                image_size_checks(text, found)
            } else {
                Vec::new()
            },
        });
        (images, issues)
    }
}

/// The sizes the document gives the images it shows, with where.
fn image_size_checks(text: &str, found: Vec<ttml_imsc::ImageSize>) -> Vec<ImageSizeCheck> {
    let offsets: Vec<usize> = found.iter().map(|i| i.at).collect();
    let places = ttml_imsc::line_columns(text, &offsets);
    found
        .into_iter()
        .map(|i| ImageSizeCheck {
            id: type5(&NAMESPACE_URL, &i.uri),
            element: i.element,
            width: i.width,
            height: i.height,
            place: format!(
                "{}: {} gives {} by {}",
                places.get(&i.at).cloned().unwrap_or_default(),
                i.what,
                i.width,
                i.height
            ),
        })
        .collect()
}

/// The document rules of [`check_timed_text_document_with_images`] on a
/// document read well-formed, and the sizes the images it shows should
/// have (from the IMSC checks).
#[allow(clippy::too_many_arguments)]
fn document_issues(
    text: &str,
    mut d: Document,
    tree: &dyn Fn() -> Result<ttml_timing::Tree, ttml_timing::NotEvaluated>,
    regxml: Option<&str>,
    profile: Option<ttml_imsc::Profile>,
    path: &Path,
    spec_ed: St2067_2Edition,
    image_sizes: &HashMap<String, (u32, u32)>,
) -> (Vec<ValidationIssue>, Vec<ttml_imsc::ImageSize>) {
    let mut issues = Vec::new();
    let on_file =
        |issue: ValidationIssue| issue.with_location(Location::new().with_file(path.to_path_buf()));
    let file = path.display();
    let imsc = imsc1::edition_for(spec_ed);
    // IMSC 1.1 §7.1 (should not): entity declarations and references.
    if let Some(ed) = imsc.filter(|_| !d.entities.is_empty()) {
        if imsc1::EntityDeclaredOrReferenced.in_edition(ed) {
            issues.push(on_file(
                ValidationIssue::from_rule(
                    &imsc1::EntityDeclaredOrReferenced,
                    ed,
                    "The timed text document defines or uses its own XML entities, which IMSC 1.1 recommends against.",
                )
                .with_detail(format!(
                    "MXF {file}: {}",
                    d.entities.iter().cloned().collect::<Vec<_>>().join(", ")
                )),
            ));
        }
    }
    if let Some(enc) = d
        .encoding
        .as_deref()
        .filter(|e| !e.eq_ignore_ascii_case("UTF-8"))
    {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st2067_2::XmlDocumentNotUtf8,
                spec_ed,
                "The timed text document of this track file is not declared as UTF-8.",
            )
            .with_detail(format!("MXF {file}: XML declaration encoding=\"{enc}\"")),
        ));
    }

    // §5.4.3: TimedTextResourceID.
    // The descriptor's values; none for a document on its own, so the
    // rules that compare the document with them do not run.
    let resource_id = regxml
        .and_then(|r| extract_field(r, "ResourceID"))
        .map(|v| bare_uuid(&v));
    if st2067_2::TimedTextResourceIdMissing.in_edition(spec_ed) && d.resource_ids.len() != 1 {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st2067_2::TimedTextResourceIdMissing,
                spec_ed,
                format!(
                    "The timed text document has {} TimedTextResourceID elements instead of one.",
                    d.resource_ids.len()
                ),
            )
            .with_detail(format!("MXF {file}: head/metadata/TimedTextResourceID")),
        ));
    }
    if let Some(rid) = &resource_id {
        for v in d.resource_ids.iter().filter(|v| bare_uuid(v) != *rid) {
            issues.push(on_file(
                ValidationIssue::from_rule(
                    &st2067_2::TimedTextResourceIdMismatch,
                    spec_ed,
                    "The timed text document names a different resource than its descriptor.",
                )
                .with_detail(format!(
                    "MXF {file}: TimedTextResourceID {v}; descriptor ResourceID urn:uuid:{rid}"
                )),
            ));
        }
    }

    // §4.2: the TimedTextResourceID (§5.4.3, a UUID) and the descriptor's
    // ResourceID it equals are RFC 4122 UUIDs. Each distinct value once.
    let mut seen = BTreeSet::new();
    let mut not_rfc4122: Vec<String> = Vec::new();
    for (what, v) in d
        .resource_ids
        .iter()
        .map(|v| ("TimedTextResourceID", bare_uuid(v)))
        .chain(
            resource_id
                .iter()
                .map(|v| ("descriptor ResourceID", v.clone())),
        )
    {
        let Ok(id) = uuid::Uuid::parse_str(&v) else {
            continue;
        };
        if !seen.insert(id) {
            continue;
        }
        if let Some(problem) = crate::validation::rfc4122_form_problem(&id) {
            not_rfc4122.push(format!("{what} urn:uuid:{id}: {problem}"));
        }
    }
    if !not_rfc4122.is_empty() {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st2067_2::UuidNotRfc4122,
                spec_ed,
                "The resource ID of the timed text document is not an RFC 4122 UUID.",
            )
            .with_detail(format!("MXF {file}: {}", not_rfc4122.join("; "))),
        ));
    }

    // §5.4.3: a single language is named by the root xml:lang.
    let tags: Vec<String> = regxml
        .and_then(|r| extract_field(r, "RFC5646LanguageTagList"))
        .map(|v| {
            v.split(|c: char| c == ',' || c.is_whitespace())
                .filter(|t| !t.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if let ([tag], Some(lang)) = (tags.as_slice(), d.root_lang.as_deref()) {
        if !same_primary_language(lang, tag) {
            issues.push(on_file(
                ValidationIssue::from_rule(
                    &st2067_2::TimedTextRootLanguage,
                    spec_ed,
                    "The language of the timed text document differs from the one its descriptor names.",
                )
                .with_detail(format!(
                    "MXF {file}: root xml:lang \"{lang}\"; RFC5646LanguageTagList {tag}"
                )),
            ));
        }
    }

    // §5.4.4: the list names every language the document declares for its
    // content: the root (with a single tag that is §5.4.3's) and the body,
    // div and p elements. und, zxx, mul and mis name no particular
    // language.
    if !tags.is_empty() {
        let root = d
            .root_lang
            .iter()
            .filter(|l| tags.len() > 1 && !l.trim().is_empty());
        let missing: Vec<&String> = root
            .chain(d.langs.iter())
            .filter(|l| !no_particular_language(l))
            .filter(|l| !tags.iter().any(|t| same_primary_language(l, t)))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if let Some(first) = missing.first() {
            issues.push(on_file(
                ValidationIssue::from_rule(
                    &st2067_2::TimedTextLanguageNotListed,
                    spec_ed,
                    format!(
                        "The timed text document uses the language \"{first}\", which its descriptor's language list does not name."
                    ),
                )
                .with_detail(format!(
                    "MXF {file}: xml:lang {}; RFC5646LanguageTagList {}",
                    missing
                        .iter()
                        .map(|l| format!("\"{l}\""))
                        .collect::<Vec<_>>()
                        .join(", "),
                    tags.join(" ")
                )),
            ));
        }

        // §5.4.4, contested readings (Warnings): a phrase in another
        // language (span) that the list does not name ...
        let span_missing: Vec<&String> = d
            .span_langs
            .iter()
            .filter(|l| !no_particular_language(l))
            .filter(|l| !tags.iter().any(|t| same_primary_language(l, t)))
            .collect();
        if let Some(first) = span_missing.first() {
            issues.push(on_file(
                ValidationIssue::from_rule(
                    &st2067_2::TimedTextSpanLanguageNotListed,
                    spec_ed,
                    format!(
                        "A phrase of the timed text document is in the language \"{first}\", which its descriptor's language list does not name."
                    ),
                )
                .with_detail(format!(
                    "MXF {file}: span xml:lang {}; RFC5646LanguageTagList {}",
                    span_missing
                        .iter()
                        .map(|l| format!("\"{l}\""))
                        .collect::<Vec<_>>()
                        .join(", "),
                    tags.join(" ")
                )),
            ));
        }

        // ... and a listed language no text or image of the body is in.
        // Only when the language of every text and image is known and
        // particular, and the
        // document names no language the list lacks (the list and the
        // document then disagree already, as reported above).
        let root_differs = matches!((tags.as_slice(), d.root_lang.as_deref()),
            ([tag], Some(lang)) if !same_primary_language(lang, tag));
        let known = !d.text_langs.is_empty()
            && d.text_langs
                .iter()
                .all(|l| !l.is_empty() && !no_particular_language(l));
        if known && missing.is_empty() && !root_differs {
            let unused: Vec<&String> = tags
                .iter()
                .filter(|t| !no_particular_language(t))
                .filter(|t| !d.text_langs.iter().any(|l| same_primary_language(l, t)))
                .collect();
            if let Some(first) = unused.first() {
                issues.push(
                    ValidationIssue::from_rule(
                        &st2067_2::TimedTextListedLanguageUnused,
                        spec_ed,
                        format!(
                            "The descriptor's language list names \"{first}\", but no text or image of the timed text document is in that language."
                        ),
                    )
                    .with_detail(format!(
                        "MXF {file}: RFC5646LanguageTagList {}; not used: {}; languages of the text and images: {}",
                        tags.join(" "),
                        unused
                            .iter()
                            .map(|l| format!("\"{l}\""))
                            .collect::<Vec<_>>()
                            .join(", "),
                        d.text_langs
                            .iter()
                            .map(|l| format!("\"{l}\""))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))
                    // At the descriptor whose list it is.
                    .with_location(Location::mxf_set(path, "DCTimedTextDescriptor")),
                );
            }
        }
    }

    // §5.4.2 (2016, 2020): what IMSC prohibits or requires, as far as the
    // attributes and elements of the document show it.
    if st2067_2::TimedTextImscProhibitedParameter.in_edition(spec_ed) && !d.prohibited.is_empty() {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st2067_2::TimedTextImscProhibitedParameter,
                spec_ed,
                "The timed text document uses timing parameters the IMSC profiles do not allow.",
            )
            .with_detail({
                let total = d.prohibited.len();
                let shown: Vec<&str> = d.prohibited.iter().take(5).map(String::as_str).collect();
                let more = if total > shown.len() {
                    format!(" (and {} more; {total} in all)", total - shown.len())
                } else {
                    String::new()
                };
                format!("MXF {file}: {}{more}", shown.join(", "))
            }),
        ));
    }
    if st2067_2::TimedTextImscParameterMissing.in_edition(spec_ed) {
        let mut missing: Vec<&str> = Vec::new();
        if d.frames && !d.root_frame_rate {
            missing.push("a time expression uses frames, but tt has no ttp:frameRate");
        }
        if d.ticks && !d.root_tick_rate {
            missing.push("a time expression uses ticks, but tt has no ttp:tickRate");
        }
        if d.px && !d.root_extent {
            missing.push("a length uses px, but tt has no tts:extent");
        }
        if !missing.is_empty() {
            issues.push(on_file(
                ValidationIssue::from_rule(
                    &st2067_2::TimedTextImscParameterMissing,
                    spec_ed,
                    "The timed text document uses frames, ticks or pixels without the rate or size IMSC requires.",
                )
                .with_detail(format!("MXF {file}: {}", missing.join("; "))),
            ));
        }
    }
    // 2013 cites SMPTE-TT, not IMSC.
    // At the descriptor, so only for a document a Track File carries.
    let image_profile = imsc.is_some() && profile == Some(ttml_imsc::Profile::Image);
    if let Some(regxml) = regxml.filter(|_| image_profile && d.text_elements > 0) {
        // At the descriptor, which says so.
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::TimedTextImscImageProfileText,
                spec_ed,
                "The timed text document holds text, but its descriptor says it is an image subtitle document.",
            )
            .with_detail(format!(
                "MXF {file}: {} p, span or br element(s); NamespaceURI {}",
                d.text_elements,
                extract_field(regxml, "NamespaceURI").unwrap_or_default().trim()
            ))
            .with_location(Location::mxf_set(
                path,
                crate::mxf::places::file_descriptor(regxml),
            )),
        );
    }

    // IMSC 1.0 §4 / 1.1 §4: a valid TTML1 / TTML2 Document Instance;
    // 2013 §5.4.2: a SMPTE-TT document (ST 2052-1:2010), so a valid TTML
    // 1.0 Document Instance with the SMPTE-TT vocabulary.
    match (imsc, d.valid.take()) {
        (Some(ed), Some(valid)) => issues.extend(
            finding_issues(valid.finish(), ed, text, &file.to_string())
                .into_iter()
                .map(on_file),
        ),
        (None, Some(valid)) if spec_ed == St2067_2Edition::V2013 => {
            let ed = crate::catalogue::st2052_1::St2052_1Edition::V2010;
            let mut found = valid.finish_smpte_tt();
            found.extend(d.smpte.take().map(|s| s.finish()).unwrap_or_default());
            issues.extend(
                finding_issues(found, ed, text, &file.to_string())
                    .into_iter()
                    .map(on_file),
            );
        }
        _ => {}
    }

    // IMSC 1.0 / 1.1: attribute values, lengths, region extents, the image
    // vocabulary each profile leaves out, and timing.
    let mut sizes = Vec::new();
    if let (Some(ed), Some(scan)) = (imsc, d.imsc.take()) {
        let (found, images) = imsc_findings(scan, ed, text, &file.to_string(), image_sizes, tree);
        issues.extend(found.into_iter().map(on_file));
        sizes = images;
    }

    // §5.4.5 / §5.4.6: referenced images and fonts are carried as Ancillary
    // Resources with Type 5 ids; a document on its own has none to check.
    let Some(regxml) = regxml else {
        return (issues, sizes);
    };
    let resources = ancillary_resources(regxml);
    // §5.4.6: font/otf is a 2020 addition.
    let font_types: &[&str] = if spec_ed == St2067_2Edition::V2020 {
        &["font/otf", "application/x-font-opentype"]
    } else {
        &["application/x-font-opentype"]
    };
    let has = |id: &str, mimes: &[&str]| {
        resources
            .iter()
            .any(|(rid, m)| rid == id && m.as_deref().is_some_and(|m| mimes.contains(&m)))
    };
    let missing_images: Vec<String> = d
        .images
        .iter()
        .filter(|uri| !has(&type5(&NAMESPACE_URL, uri), &["image/png"]))
        .map(|uri| format!("{uri} (expected urn:uuid:{})", type5(&NAMESPACE_URL, uri)))
        .collect();
    if !missing_images.is_empty() {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st2067_2::TimedTextImageResourceMissing,
                spec_ed,
                format!(
                    "{} image(s) the timed text document uses are not carried in the track file.",
                    missing_images.len()
                ),
            )
            .with_detail(format!(
                "MXF {file}: no image/png Ancillary Resource for {}",
                missing_images.join(", ")
            )),
        ));
    }
    let missing_fonts: Vec<String> = d
        .fonts
        .iter()
        .filter(|f| !has(&type5(&NAMESPACE_FONT, f), font_types))
        .map(|f| format!("{f} (expected urn:uuid:{})", type5(&NAMESPACE_FONT, f)))
        .collect();
    if !missing_fonts.is_empty() {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st2067_2::TimedTextFontResourceMissing,
                spec_ed,
                format!(
                    "{} font(s) the timed text document uses are not carried in the track file.",
                    missing_fonts.len()
                ),
            )
            .with_detail(format!(
                "MXF {file}: no font Ancillary Resource for {}",
                missing_fonts.join(", ")
            )),
        ));
    }
    (issues, sizes)
}

/// The issues of the IMSC attribute checks, each naming its places in the
/// document by line and column, and the sizes the images the document shows
/// should have.
fn imsc_findings(
    scan: ttml_imsc::Scan,
    ed: imsc1::Imsc1Edition,
    doc: &str,
    file: &str,
    image_sizes: &HashMap<String, (u32, u32)>,
    tree: &dyn Fn() -> Result<ttml_timing::Tree, ttml_timing::NotEvaluated>,
) -> (Vec<ValidationIssue>, Vec<ttml_imsc::ImageSize>) {
    let size = |uri: &str| image_sizes.get(&type5(&NAMESPACE_URL, uri)).copied();
    let (findings, images) = scan.finish_with(doc, tree, &size);
    (finding_issues(findings, ed, doc, file), images)
}

/// The issues of `findings` of IMSC edition `ed`, each naming its places in
/// `doc` by line and column.
fn finding_issues<E: crate::diagnostics::rule::Edition>(
    findings: Vec<ttml_imsc::Finding<E>>,
    ed: E,
    doc: &str,
    file: &str,
) -> Vec<ValidationIssue> {
    let offsets: Vec<usize> = findings
        .iter()
        .flat_map(|f| f.places.iter().map(|(at, _)| *at))
        .collect();
    let places = ttml_imsc::line_columns(doc, &offsets);
    findings
        .into_iter()
        .filter(|f| f.rule.in_edition(ed))
        .map(|f| {
            let shown: Vec<String> = f
                .places
                .iter()
                .map(|(at, what)| {
                    let place = places.get(at).cloned().unwrap_or_default();
                    let what = if what.is_empty() {
                        start_tag(doc, *at)
                    } else {
                        what.clone()
                    };
                    format!("{place}: {what}")
                })
                .collect();
            let more = if f.total > shown.len() {
                format!(" (and {} more; {} in all)", f.total - shown.len(), f.total)
            } else {
                String::new()
            };
            ValidationIssue::from_rule(f.rule, ed, f.message)
                .with_detail(format!("MXF {file}: {}{more}", shown.join("; ")))
        })
        .collect()
}

/// The start tag at byte offset `at` of `doc`, at most 80 characters.
pub(crate) fn start_tag(doc: &str, at: usize) -> String {
    let rest = doc.get(at..).unwrap_or_default();
    let end = rest.find('>').map_or(rest.len(), |i| i + 1);
    let tag = &rest[..end];
    let mut out: String = tag.chars().take(80).collect();
    if tag.chars().nth(80).is_some() {
        out.push('…');
    }
    out
}

/// (2013, 2016 §5.4.5) no two image resources share a URI. Read from the
/// header metadata only: two image Ancillary Resources with one id (the id
/// is made from the URI).
pub fn check_ancillary_resource_ids(
    regxml: &str,
    path: &Path,
    spec_ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    if !st2067_2::TimedTextImageUriDuplicate.in_edition(spec_ed)
        || !crate::mxf::timed_text::is_timed_text(regxml)
    {
        return issues;
    }
    let mut seen: Vec<String> = Vec::new();
    let mut dup: BTreeSet<String> = BTreeSet::new();
    // The first sub-descriptor (from 1) whose id an earlier one has.
    let mut first_dup: Option<usize> = None;
    for (k, sub) in extract_all_fields(regxml, "DCTimedTextResourceSubDescriptor")
        .iter()
        .enumerate()
    {
        let Some(id) = extract_field(sub, "AncillaryResourceID").map(|id| bare_uuid(&id)) else {
            continue;
        };
        if extract_field(sub, "MIMEType").as_deref().map(str::trim) != Some("image/png") {
            continue;
        }
        if seen.contains(&id) {
            first_dup.get_or_insert(k + 1);
            dup.insert(id);
        } else {
            seen.push(id);
        }
    }
    if !dup.is_empty() {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::TimedTextImageUriDuplicate,
                spec_ed,
                "Two image resources of this timed text track file have the same id, so they share a URI.",
            )
            .with_detail(format!(
                "MXF {}: image/png AncillaryResourceID {} is used by more than one resource",
                path.display(),
                dup.into_iter().collect::<Vec<_>>().join(", ")
            ))
            .with_location(Location::mxf_set(
                path,
                format!(
                    "DCTimedTextResourceSubDescriptor[{}]",
                    first_dup.unwrap_or(1)
                ),
            )),
        );
    }
    issues
}

/// The Ancillary Resources of a timed text Track File, from its header
/// metadata: AncillaryResourceID, MIMEType and EssenceStreamID.
fn ancillary_resource_streams(regxml: &str) -> Vec<(String, Option<String>, Option<u32>)> {
    extract_all_fields(regxml, "DCTimedTextResourceSubDescriptor")
        .iter()
        .filter_map(|sub| {
            let id = extract_field(sub, "AncillaryResourceID")?;
            let mime = extract_field(sub, "MIMEType").map(|m| m.trim().to_string());
            let sid = extract_field(sub, "EssenceStreamID").and_then(|v| v.trim().parse().ok());
            Some((bare_uuid(&id), mime, sid))
        })
        .collect()
}

/// The EssenceStreamID of each DCTimedTextResourceSubDescriptor of the
/// header metadata, in order; `None` for one without a readable value.
pub(crate) fn ancillary_resource_stream_ids(regxml: &str) -> Vec<Option<u32>> {
    extract_all_fields(regxml, "DCTimedTextResourceSubDescriptor")
        .iter()
        .map(|sub| extract_field(sub, "EssenceStreamID").and_then(|v| v.trim().parse().ok()))
        .collect()
}

/// The PNG signature (ISO/IEC 15948 §5.2).
const PNG_SIGNATURE: [u8; 8] = crate::mxf::png::SIGNATURE;

/// Bytes read from the start of each image and font resource whose
/// chunks or header only are read.
pub const RESOURCE_HEAD: u64 = 64 * 1024;

/// Most bytes of an image resource read to check it is a PNG file. An
/// image resource is read whole up to this size; of a larger one only
/// these bytes are checked: image data that does not end within them is
/// not inflated, and the bytes after them are not read.
pub const PNG_READ_LIMIT: u64 = 64 * 1024 * 1024;

/// The sRGB values of the PNG cHRM chunk (white point, red, green, blue,
/// x then y, times 100000; PNG §11.3.3.1) and of gAMA (§11.3.3.2).
const SRGB_CHRM: [u32; 8] = [31270, 32900, 64000, 33000, 30000, 60000, 15000, 6000];
const SRGB_GAMA: u32 = 45455;

/// Why a PNG file declares a colour space other than sRGB, or `None`: its
/// chunks before IDAT (as far as `head` holds them) are read; an sRGB
/// chunk declares sRGB (§11.3.3.5); an iCCP chunk gives an ICC profile,
/// which colour management uses in place of cHRM and gAMA (§11.3.3.3), so
/// a file with one is not reported (the profile is not read); and
/// otherwise a cHRM chunk with a chromaticity more than 0.01 from sRGB's,
/// or a gAMA more than 5% from 1/2.2, declares another space. A file with
/// none of these declares no colour space and is not reported.
fn png_not_srgb(head: &[u8]) -> Option<String> {
    let mut at = 8usize;
    let mut found = None;
    while let Some(c) = head.get(at..at + 8) {
        let len = u32::from_be_bytes([c[0], c[1], c[2], c[3]]) as usize;
        let kind = &c[4..8];
        let data = head.get(at + 8..(at + 8).checked_add(len)?);
        match (kind, data) {
            (b"IDAT" | b"IEND", _) => break,
            (b"sRGB" | b"iCCP", _) => return None,
            (b"cHRM", Some(d)) if d.len() == 32 => {
                let v: Vec<u32> = d
                    .chunks(4)
                    .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
                    .collect();
                if v.iter().zip(SRGB_CHRM).any(|(a, b)| a.abs_diff(b) > 1000) {
                    found.get_or_insert_with(|| {
                        format!(
                            "its cHRM chunk gives white point ({:.4}, {:.4}) and primaries ({:.4}, {:.4}), ({:.4}, {:.4}), ({:.4}, {:.4}), not those of sRGB",
                            v[0] as f64 / 1e5, v[1] as f64 / 1e5, v[2] as f64 / 1e5, v[3] as f64 / 1e5,
                            v[4] as f64 / 1e5, v[5] as f64 / 1e5, v[6] as f64 / 1e5, v[7] as f64 / 1e5
                        )
                    });
                }
            }
            (b"gAMA", Some(d)) if d.len() == 4 => {
                let g = u32::from_be_bytes([d[0], d[1], d[2], d[3]]);
                if g.abs_diff(SRGB_GAMA) * 20 > SRGB_GAMA {
                    found.get_or_insert_with(|| {
                        format!(
                            "its gAMA chunk gives an encoding gamma of {:.5}, not the 0.45455 of sRGB",
                            g as f64 / 1e5
                        )
                    });
                }
            }
            (_, None) => break,
            _ => {}
        }
        // Length, type, data and CRC.
        at = at.checked_add(12)?.checked_add(len)?;
    }
    found
}

/// The first four bytes of an OpenType font file (ISO/IEC 14496-22 §5.2,
/// §5.1 for a collection): sfnt version 00010000h or 'OTTO', or 'ttcf'.
/// The tag 'true' is accepted too: ISO/IEC 14496-22 says only that it
/// should not be used for OpenType fonts, so a font that carries it is
/// not reported.
const OPENTYPE_TAGS: [[u8; 4]; 4] = [[0, 1, 0, 0], *b"OTTO", *b"ttcf", *b"true"];

/// Whether [`check_ancillary_resource_formats`] can find anything in the
/// Track File: a timed text Track File with an Ancillary Resource of the
/// kind the edition checks (images in 2013 and 2016, fonts in 2020).
/// When it cannot, the Generic Stream partitions need not be read.
pub fn checks_resource_formats(regxml: &str, spec_ed: St2067_2Edition) -> bool {
    let png = st2067_2::TimedTextImageNotPng.in_edition(spec_ed)
        || st2067_2::TimedTextImageNotSrgb.in_edition(spec_ed)
        || imsc_png(spec_ed).is_some()
        || imsc_phys(spec_ed).is_some()
        || imsc_size(spec_ed).is_some();
    let otf = st2067_2::TimedTextFontNotOpenType.in_edition(spec_ed);
    (png || otf)
        && crate::mxf::timed_text::is_timed_text(regxml)
        && ancillary_resource_streams(regxml)
            .iter()
            .any(|(_, mime, sid)| {
                sid.is_some()
                    && match mime.as_deref() {
                        Some("image/png") => png,
                        Some("font/otf" | "application/x-font-opentype") => otf,
                        _ => false,
                    }
            })
}

/// The bytes read from the start of a resource of `mime` to judge it, or
/// `None` when the edition does not judge such a resource: the whole PNG
/// file (up to [`PNG_READ_LIMIT`]) of an image whose format is checked
/// (2013 and 2016, and under IMSC 1.1 an image the document references);
/// the chunks before IDAT (up to [`RESOURCE_HEAD`]) of an
/// image whose chunks are read (in 2020 for its color space, and under
/// IMSC an image the document references, for its pHYs chunk); the sfnt
/// version (4 bytes) of a font in 2020.
fn bytes_to_read(mime: Option<&str>, png: bool, chunks: bool, otf: bool) -> Option<u64> {
    match mime {
        Some("image/png") if png => Some(PNG_READ_LIMIT),
        Some("image/png") if chunks => Some(RESOURCE_HEAD),
        Some("font/otf" | "application/x-font-opentype") if otf => Some(4),
        _ => None,
    }
}

/// (2013, 2016 §5.4.5) image resources are PNG files; (2020 §5.4.5)
/// image resources are in sRGB; (2020 §5.4.6) font resources are OpenType
/// font files; (IMSC 1.1 §9.4.5.1) the images the document references,
/// whose ids `images` holds ([`referenced_images`]), are PNG files;
/// (IMSC 1.0 §8.3, 1.1 §9.3) their pHYs chunk gives square pixels; (IMSC
/// 1.0 §8.3, 1.1 §9.4.4, §9.4.5.1) they have the size in pixels the
/// document gives them (`images` sizes). Each Ancillary Resource is found by its EssenceStreamID
/// among the Generic Stream partitions `streams` (BodySID, offset and
/// length of the resource's bytes; the first partition of a BodySID
/// counts). `read(i, n)` reads the first `n` bytes of `streams[i]`; only
/// the bytes a check needs are read ([`bytes_to_read`]), and each
/// resource is judged as it is read, so at most one buffer is held. A
/// resource whose stream is not there, has no bytes or cannot be read is
/// not checked here: the caller leaves out encrypted resources and
/// partitions without a Generic Stream Data Element.
pub fn check_ancillary_resource_formats(
    regxml: &str,
    streams: &[(u32, u64, u64)],
    read: &mut dyn FnMut(usize, usize) -> Option<Vec<u8>>,
    images: Option<&DocumentImages>,
    path: &Path,
    spec_ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    if !crate::mxf::timed_text::is_timed_text(regxml) {
        return Vec::new();
    }
    resource_formats(
        ancillary_resource_streams(regxml),
        streams,
        read,
        images,
        path,
        spec_ed,
    )
}

/// [`check_ancillary_resource_formats`] on the resources given as the
/// Ancillary Resources of a Track File would be: AncillaryResourceID (bare
/// UUID), MIME type and EssenceStreamID of each. A timed text document
/// validated on its own gives the image files it references this way.
pub(crate) fn resource_formats(
    resources: Vec<(String, Option<String>, Option<u32>)>,
    streams: &[(u32, u64, u64)],
    read: &mut dyn FnMut(usize, usize) -> Option<Vec<u8>>,
    images: Option<&DocumentImages>,
    path: &Path,
    spec_ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let png = st2067_2::TimedTextImageNotPng.in_edition(spec_ed);
    let otf = st2067_2::TimedTextFontNotOpenType.in_edition(spec_ed);
    let srgb = st2067_2::TimedTextImageNotSrgb.in_edition(spec_ed);
    let (imsc_png, imsc_phys) = (imsc_png(spec_ed), imsc_phys(spec_ed));
    let referenced = |id: &str| images.is_some_and(|d| d.ids.contains(id));
    // The sizes the document gives each image (IMSC 1.0 §8.3, 1.1 §9.4.4,
    // §9.4.5.1), by AncillaryResourceID.
    let imsc_size = imsc_size(spec_ed);
    let mut sizes: std::collections::HashMap<&str, Vec<&ImageSizeCheck>> =
        std::collections::HashMap::new();
    if let (Some(ed), Some(d)) = (imsc_size, images) {
        for c in &d.sizes {
            let rule: &crate::diagnostics::rule::Rule<imsc1::Imsc1Edition> = if c.element {
                &imsc1::ImageElementExtent
            } else {
                &imsc1::BackgroundImageSize
            };
            if rule.in_edition(ed) {
                sizes.entry(c.id.as_str()).or_default().push(c);
            }
        }
    }
    // Per rule (smpte:backgroundImage, image element): up to MAX_PLACES
    // mismatches, how many in all, and where the first is.
    let mut wrong_size: [(Vec<String>, usize, Option<u64>); 2] = Default::default();
    let mut imsc_not_png: Vec<String> = Vec::new();
    let mut not_square: Vec<String> = Vec::new();
    let (mut imsc_png_at, mut phys_at) = (None, None);
    let mut by_sid: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
    for (i, (sid, ..)) in streams.iter().enumerate() {
        by_sid.entry(*sid).or_insert(i);
    }
    let mut not_png: Vec<String> = Vec::new();
    let mut not_otf: Vec<String> = Vec::new();
    let mut not_srgb: Vec<String> = Vec::new();
    // The partition of the first resource of each kind that is not.
    let (mut png_at, mut otf_at, mut srgb_at) = (None, None, None);
    for (id, mime, sid) in resources {
        let imsc_image = referenced(&id);
        let expected = sizes.get(id.as_str());
        let Some(want) = bytes_to_read(
            mime.as_deref(),
            png || (imsc_png.is_some() && imsc_image),
            srgb || (imsc_phys.is_some() && imsc_image) || expected.is_some(),
            otf,
        ) else {
            continue;
        };
        let Some(i) = sid.and_then(|sid| by_sid.get(&sid).copied()) else {
            continue;
        };
        let (_, at, len) = &streams[i];
        let n = usize::try_from(want.min(*len)).unwrap_or(0);
        if n == 0 {
            continue;
        }
        let Some(head) = read(i, n) else {
            continue;
        };
        let head = &head[..];
        let hex = || {
            head.iter()
                .take(8)
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        };
        match mime.as_deref() {
            Some("image/png") => {
                let signature = head.starts_with(&PNG_SIGNATURE);
                let imsc_judged = imsc_png.is_some() && imsc_image;
                if png || imsc_judged {
                    // The whole file was read, unless it is larger than
                    // PNG_READ_LIMIT.
                    let problems = crate::mxf::png::problems(head, n as u64 == *len);
                    if !problems.is_empty() {
                        let why = format!("urn:uuid:{id} {}", problems.join("; "));
                        if png {
                            png_at.get_or_insert(*at);
                            not_png.push(why.clone());
                        }
                        if imsc_judged {
                            imsc_png_at.get_or_insert(*at);
                            imsc_not_png.push(why);
                        }
                    }
                }
                if srgb && signature {
                    if let Some(why) = png_not_srgb(head) {
                        srgb_at.get_or_insert(*at);
                        not_srgb.push(format!("urn:uuid:{id}: {why}"));
                    }
                }
                if let (Some(expected), Some((w, h))) = (expected, png_size(head)) {
                    for c in expected {
                        if (c.width - f64::from(w)).abs() > 1e-6
                            || (c.height - f64::from(h)).abs() > 1e-6
                        {
                            let (shown, total, first) = &mut wrong_size[usize::from(c.element)];
                            first.get_or_insert(*at);
                            *total += 1;
                            if shown.len() < ttml_imsc::MAX_PLACES {
                                shown.push(format!(
                                    "urn:uuid:{id} is {w} by {h} pixels; {}",
                                    c.place
                                ));
                            }
                        }
                    }
                }
                if imsc_phys.is_some() && signature && referenced(&id) {
                    if let Some(why) = png_pixels_not_square(head) {
                        phys_at.get_or_insert(*at);
                        not_square.push(format!("urn:uuid:{id}: {why}"));
                    }
                }
            }
            Some("font/otf" | "application/x-font-opentype")
                if otf && !OPENTYPE_TAGS.iter().any(|t| head.starts_with(t)) =>
            {
                otf_at.get_or_insert(*at);
                not_otf.push(format!("urn:uuid:{id} starts with {}", hex()));
            }
            _ => {}
        }
    }
    let at = |offset: Option<u64>| {
        let mut loc = Location::new().with_file(path.to_path_buf());
        loc.offset = offset;
        loc
    };
    if !not_png.is_empty() {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::TimedTextImageNotPng,
                spec_ed,
                match not_png.len() {
                    1 => "An image resource of this timed text track file is not a valid PNG file."
                        .to_string(),
                    n => format!(
                        "{n} image resources of this timed text track file are not valid PNG files."
                    ),
                },
            )
            .with_detail(format!(
                "MXF {}: image/png Ancillary Resource {}",
                path.display(),
                not_png.join(" | ")
            ))
            .with_location(at(png_at)),
        );
    }
    if !not_srgb.is_empty() {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::TimedTextImageNotSrgb,
                spec_ed,
                match not_srgb.len() {
                    1 => "An image resource of this timed text track file declares a color space other than sRGB."
                        .to_string(),
                    n => format!(
                        "{n} image resources of this timed text track file declare a color space other than sRGB."
                    ),
                },
            )
            .with_detail(format!(
                "MXF {}: image/png Ancillary Resource {}",
                path.display(),
                not_srgb.join("; ")
            ))
            .with_location(at(srgb_at)),
        );
    }
    if !not_otf.is_empty() {
        issues.push(
            ValidationIssue::from_rule(
                &st2067_2::TimedTextFontNotOpenType,
                spec_ed,
                match not_otf.len() {
                    1 => "A font resource of this timed text track file is not an OpenType font file."
                        .to_string(),
                    n => format!(
                        "{n} font resources of this timed text track file are not OpenType font files."
                    ),
                },
            )
            .with_detail(format!(
                "MXF {}: font Ancillary Resource {}; an OpenType font file starts with 00010000, 'OTTO' or, for a collection, 'ttcf' (ISO/IEC 14496-22)",
                path.display(),
                not_otf.join(", ")
            ))
            .with_location(at(otf_at)),
        );
    }
    if let (Some(ed), false) = (imsc_png, imsc_not_png.is_empty()) {
        issues.push(
            ValidationIssue::from_rule(
                &imsc1::ImageNotPng,
                ed,
                match imsc_not_png.len() {
                    1 => "An image the timed text document shows is not a valid PNG file."
                        .to_string(),
                    n => {
                        format!("{n} images the timed text document shows are not valid PNG files.")
                    }
                },
            )
            .with_detail(format!(
                "MXF {}: image/png Ancillary Resource {}",
                path.display(),
                imsc_not_png.join(" | ")
            ))
            .with_location(at(imsc_png_at)),
        );
    }
    if let Some(ed) = imsc_size {
        let [background, element] = wrong_size;
        for (rule, (found, total, first), one, many) in [
            (
                &imsc1::BackgroundImageSize,
                background,
                "An image the timed text document shows with smpte:backgroundImage is not the size of its region.",
                "images the timed text document shows with smpte:backgroundImage are not the size of their region.",
            ),
            (
                &imsc1::ImageElementExtent,
                element,
                "An image the timed text document shows is not the size its image element gives in tts:extent.",
                "images the timed text document shows are not the size their image element gives in tts:extent.",
            ),
        ] {
            if found.is_empty() || !rule.in_edition(ed) {
                continue;
            }
            issues.push(
                ValidationIssue::from_rule(
                    rule,
                    ed,
                    match total {
                        1 => one.to_string(),
                        n => format!("{n} {many}"),
                    },
                )
                .with_detail(format!(
                    "MXF {}: image/png Ancillary Resource {}{}",
                    path.display(),
                    found.join(" | "),
                    if total > found.len() {
                        format!(" (and {} more; {total} in all)", total - found.len())
                    } else {
                        String::new()
                    }
                ))
                .with_location(at(first)),
            );
        }
    }
    if let (Some(ed), false) = (imsc_phys, not_square.is_empty()) {
        issues.push(
            ValidationIssue::from_rule(
                &imsc1::ImagePixelsNotSquare,
                ed,
                match not_square.len() {
                    1 => "An image the timed text document shows has pixels that are not square, so it would be drawn stretched.".to_string(),
                    n => format!("{n} images the timed text document shows have pixels that are not square, so they would be drawn stretched."),
                },
            )
            .with_detail(format!(
                "MXF {}: image/png Ancillary Resource {}",
                path.display(),
                not_square.join("; ")
            ))
            .with_location(at(phys_at)),
        );
    }
    issues
}

/// Why the pHYs chunk of a PNG file gives pixels that are not square, or
/// `None`: the chunks before IDAT (as far as `head` holds them) are read
/// for a pHYs chunk (PNG Second Edition §11.3.5.3), whose pixels per unit
/// along X and Y are equal for square pixels. A file without one has
/// square pixels.
fn png_pixels_not_square(head: &[u8]) -> Option<String> {
    let mut at = 8usize;
    while let Some(c) = head.get(at..at + 8) {
        let len = u32::from_be_bytes([c[0], c[1], c[2], c[3]]) as usize;
        match &c[4..8] {
            b"IDAT" | b"IEND" => break,
            b"pHYs" => {
                let d = head.get(at + 8..at + 17)?;
                let x = u32::from_be_bytes([d[0], d[1], d[2], d[3]]);
                let y = u32::from_be_bytes([d[4], d[5], d[6], d[7]]);
                let unit = if d[8] == 1 { "metre" } else { "unit" };
                return (x != y).then(|| {
                    format!("its pHYs chunk gives {x} pixels per {unit} across and {y} down")
                });
            }
            _ => {}
        }
        // Length, type, data and CRC.
        at = at.checked_add(12)?.checked_add(len)?;
    }
    None
}

/// The width and height IHDR gives of each image/png Ancillary Resource of
/// the timed text Track File described by `regxml`, by
/// AncillaryResourceID, for the Hypothetical Render Model of IMSC. The
/// streams are found and read as for [`check_ancillary_resource_formats`],
/// the first 24 bytes of each; a resource that cannot be read, or does not
/// start with a PNG signature and IHDR chunk, is left out.
pub fn ancillary_image_sizes(
    regxml: &str,
    streams: &[(u32, u64, u64)],
    read: &mut dyn FnMut(usize, usize) -> Option<Vec<u8>>,
) -> HashMap<String, (u32, u32)> {
    let mut out = HashMap::new();
    if !crate::mxf::timed_text::is_timed_text(regxml) {
        return out;
    }
    let mut by_sid: HashMap<u32, usize> = HashMap::new();
    for (i, (sid, ..)) in streams.iter().enumerate() {
        by_sid.entry(*sid).or_insert(i);
    }
    for (id, mime, sid) in ancillary_resource_streams(regxml) {
        if mime.as_deref() != Some("image/png") || out.contains_key(&id) {
            continue;
        }
        let Some(i) = sid.and_then(|sid| by_sid.get(&sid).copied()) else {
            continue;
        };
        let n = usize::try_from(streams[i].2.min(24)).unwrap_or(0);
        if n < 24 {
            continue;
        }
        if let Some(size) = read(i, n).as_deref().and_then(png_size) {
            out.insert(id, size);
        }
    }
    out
}

/// The width and height IHDR gives, when `head` starts with the PNG
/// signature and an IHDR chunk (ISO/IEC 15948 §11.2.2).
fn png_size(head: &[u8]) -> Option<(u32, u32)> {
    if !head.starts_with(&PNG_SIGNATURE) || head.get(12..16)? != b"IHDR" {
        return None;
    }
    let d = head.get(16..24)?;
    Some((
        u32::from_be_bytes([d[0], d[1], d[2], d[3]]),
        u32::from_be_bytes([d[4], d[5], d[6], d[7]]),
    ))
}

/// The images a document shows: the AncillaryResourceIDs of those it
/// references, and the size in pixels the document gives some of them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DocumentImages {
    pub ids: BTreeSet<String>,
    pub sizes: Vec<ImageSizeCheck>,
}

/// The size in pixels the document gives an image: the px tts:extent of
/// the region a div with smpte:backgroundImage is presented in (IMSC 1.0
/// §8.3, 1.1 §9.4.5.1), or the tts:extent of an image element (1.1 §9.4.4).
#[derive(Debug, Clone, PartialEq)]
pub struct ImageSizeCheck {
    /// The AncillaryResourceID of the image.
    pub id: String,
    /// An image element, else smpte:backgroundImage.
    pub element: bool,
    pub width: f64,
    pub height: f64,
    /// Where in the document, and what gives the size.
    pub place: String,
}

/// The images `doc` shows and the sizes it gives them, for the IMSC
/// checks of [`check_ancillary_resource_formats`]: the AncillaryResourceIDs
/// of the images it references with smpte:backgroundImage, or (2020) with
/// the src of an image element (the Type 5 UUIDs of their URIs, ST 2067-2
/// §5.4.5), and, when the Timed Text Descriptor in `regxml` names the
/// Image Profile, the sizes it gives them. `None` when the document is not UTF-8 or not
/// well-formed, or the edition applies no IMSC image check.
pub fn referenced_images(
    doc: &[u8],
    regxml: &str,
    spec_ed: St2067_2Edition,
) -> Option<DocumentImages> {
    imsc_png(spec_ed)
        .or(imsc_phys(spec_ed))
        .or(imsc_size(spec_ed))?;
    let text = std::str::from_utf8(doc).ok()?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // Only the Image Profile gives images sizes to check: the full IMSC
    // scan is not run for any other.
    let image_profile = ttml_imsc::profile(regxml, spec_ed) == Some(ttml_imsc::Profile::Image);
    let scan = imsc_size(spec_ed)
        .filter(|_| image_profile)
        .map(|ed| ttml_imsc::Scan::new(ed, Some(ttml_imsc::Profile::Image)));
    let d = read_document(text, spec_ed, scan).ok()?;
    let ids = d
        .images
        .iter()
        .map(|uri| type5(&NAMESPACE_URL, uri))
        .collect();
    let found = d.imsc.map(|s| s.finish_images()).unwrap_or_default();
    let sizes = image_size_checks(text, found);
    Some(DocumentImages { ids, sizes })
}

/// The image URIs `text` references, as the document of a Track File of
/// `spec_ed` is read for them (smpte:backgroundImage, and in 2020 the src of
/// an image element; neither a fragment nor a data: URL); `None` when it is
/// not well-formed XML.
pub(crate) fn image_uris(text: &str, spec_ed: St2067_2Edition) -> Option<BTreeSet<String>> {
    read_with(text, spec_ed, None, None, false)
        .ok()
        .map(|d| d.images)
}

/// The AncillaryResourceID a Track File gives the image `uri` (ST 2067-2
/// §5.4.5: the Type 5 UUID of the URI), as a bare UUID.
pub(crate) fn image_resource_id(uri: &str) -> String {
    type5(&NAMESPACE_URL, uri)
}

/// The width and height the IHDR chunk of a PNG file gives, from its first
/// 24 bytes or more.
pub(crate) fn png_dimensions(head: &[u8]) -> Option<(u32, u32)> {
    png_size(head)
}

/// Why `text` is not well-formed XML, read with no IMSC edition: where,
/// what, and whether it is only a limit of the reader. `None` when it is.
pub(crate) fn not_well_formed(text: &str) -> Option<(String, String, bool)> {
    // The edition only decides which image URIs and font names are kept,
    // and nothing of them is used here.
    match read_document(text, St2067_2Edition::V2020, None) {
        Ok(_) => None,
        Err(why) => Some((why.place(text), why.what.clone(), why.limit)),
    }
}

/// The IMSC edition in which the images a document references are
/// checked to be PNG (IMSC 1.1 §9.4.5.1; under IMSC 1.0 ST 2067-2
/// TimedTextImageNotPng reports it).
fn imsc_png(spec_ed: St2067_2Edition) -> Option<imsc1::Imsc1Edition> {
    imsc1::edition_for(spec_ed).filter(|e| imsc1::ImageNotPng.in_edition(*e))
}

/// The IMSC edition in which the size of the images a document shows is
/// compared with the size the document gives them (IMSC 1.0 §8.3, 1.1
/// §9.4.4, §9.4.5.1).
fn imsc_size(spec_ed: St2067_2Edition) -> Option<imsc1::Imsc1Edition> {
    imsc1::edition_for(spec_ed).filter(|e| {
        imsc1::BackgroundImageSize.in_edition(*e) || imsc1::ImageElementExtent.in_edition(*e)
    })
}

/// The IMSC edition in which the pHYs chunk of the images a document
/// references is checked (IMSC 1.0 §8.3, 1.1 §9.3).
fn imsc_phys(spec_ed: St2067_2Edition) -> Option<imsc1::Imsc1Edition> {
    imsc1::edition_for(spec_ed).filter(|e| imsc1::ImagePixelsNotSquare.in_edition(*e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::Edition;

    /// [`check_ancillary_resource_formats`] on streams held in memory
    /// (BodySID, offset, bytes).
    fn formats(
        x: &str,
        streams: &[(u32, u64, Vec<u8>)],
        path: &Path,
        ed: St2067_2Edition,
    ) -> Vec<ValidationIssue> {
        formats_of(x, streams, None, path, ed)
    }

    /// [`formats`], with the ids of the images the document references.
    fn formats_of(
        x: &str,
        streams: &[(u32, u64, Vec<u8>)],
        images: Option<&BTreeSet<String>>,
        path: &Path,
        ed: St2067_2Edition,
    ) -> Vec<ValidationIssue> {
        let meta: Vec<(u32, u64, u64)> = streams
            .iter()
            .map(|(sid, at, b)| (*sid, *at, b.len() as u64))
            .collect();
        let images = images.map(|ids| DocumentImages {
            ids: ids.clone(),
            sizes: Vec::new(),
        });
        check_ancillary_resource_formats(
            x,
            &meta,
            &mut |i, n| Some(streams[i].2[..n].to_vec()),
            images.as_ref(),
            path,
            ed,
        )
    }

    #[test]
    fn type5_ids_match_the_examples_of_the_standard() {
        // 2016 and 2020 §5.4.5, §5.4.6.
        assert_eq!(
            type5(&NAMESPACE_URL, "animage.png"),
            "1c939cc8-f4b5-503b-9c47-f7445a85ba11"
        );
        assert_eq!(
            type5(&NAMESPACE_FONT, "Arial"),
            "fe16f8e4-57a9-56b5-a93c-6c27d6f61619"
        );
        // 2013 §5.4.5.
        assert_eq!(
            type5(&NAMESPACE_URL, "file:///animage.png"),
            "2d04c0ff-b414-5d42-8d99-5a0eff714b1a"
        );
    }

    const RID: &str = "f11df682-3d2f-4b4a-862f-e460b94bd366";

    fn regxml(tags: &str, resources: &[(&str, &str)]) -> String {
        let subs: String = resources
            .iter()
            .map(|(id, mime)| {
                format!(
                    "<ns1:DCTimedTextResourceSubDescriptor><ns2:AncillaryResourceID>urn:uuid:{id}</ns2:AncillaryResourceID>\
                     <ns2:MIMEType>{mime}</ns2:MIMEType></ns1:DCTimedTextResourceSubDescriptor>"
                )
            })
            .collect();
        format!(
            "<ns1:DCTimedTextDescriptor><ns2:ResourceID>urn:uuid:{RID}</ns2:ResourceID>\
             <ns2:RFC5646LanguageTagList>{tags}</ns2:RFC5646LanguageTagList>{subs}</ns1:DCTimedTextDescriptor>"
        )
    }

    fn doc(lang: &str, rid: Option<&str>, body: &str) -> String {
        let meta = rid
            .map(|r| format!("<metadata><TimedTextResourceID xmlns=\"http://www.smpte-ra.org/schemas/2067-2/2013\">urn:uuid:{r}</TimedTextResourceID></metadata>"))
            .unwrap_or_default();
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml" xmlns:tts="http://www.w3.org/ns/ttml#styling" xmlns:smpte="http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt" xml:lang="{lang}">
<head>{meta}</head><body begin="0s" end="1s">{body}</body></tt>"#
        )
    }

    /// The codes of a document, but those of the TTML validity rules: the
    /// documents of the tests of other rules are not all valid TTML (a p
    /// directly in body, for one). [`all_codes`] keeps them.
    fn codes(doc: &str, regxml: &str, ed: St2067_2Edition) -> Vec<String> {
        all_codes(doc, regxml, ed)
            .into_iter()
            .filter(|c| !c.contains("/Ttml") && !c.starts_with("ST2052-1"))
            .collect()
    }

    fn all_codes(doc: &str, regxml: &str, ed: St2067_2Edition) -> Vec<String> {
        check_timed_text_document(doc.as_bytes(), regxml, Path::new("/tt.mxf"), ed)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    const ALL: [St2067_2Edition; 3] = [
        St2067_2Edition::V2013,
        St2067_2Edition::V2016,
        St2067_2Edition::V2020,
    ];

    #[test]
    fn a_conforming_document_is_accepted() {
        let img = type5(&NAMESPACE_URL, "a.png");
        let font = type5(&NAMESPACE_FONT, "Arial");
        let x = regxml(
            "en",
            &[(&img, "image/png"), (&font, "application/x-font-opentype")],
        );
        let d = doc(
            "en",
            Some(RID),
            r#"<div smpte:backgroundImage="a.png"/><div><p tts:fontFamily="Arial, proportionalSansSerif">x</p></div>"#,
        );
        for ed in [St2067_2Edition::V2016, St2067_2Edition::V2020] {
            assert!(all_codes(&d, &x, ed).is_empty(), "{ed:?}");
        }
        // Under 2013 with the SMPTE-TT profile designator, which the
        // documents of these tests leave out (a warning when they do).
        let profiled = d.replacen(
            " xml:lang=",
            " xmlns:ttp=\"http://www.w3.org/ns/ttml#parameter\" ttp:profile=\"http://www.smpte-ra.org/schemas/2052-1/2010/profiles/smpte-tt-full\" xml:lang=",
            1,
        );
        assert!(all_codes(&profiled, &x, St2067_2Edition::V2013).is_empty());
        assert_eq!(
            all_codes(&d, &x, St2067_2Edition::V2013),
            ["ST2052-1:2010:5.8/ProfileDesignator"]
        );
    }

    #[test]
    fn resource_id_rules_per_edition() {
        let x = regxml("en", &[]);
        // Absent: a requirement of 2013 only.
        let none = doc("en", None, "");
        assert_eq!(
            codes(&none, &x, St2067_2Edition::V2013),
            ["ST2067-2:2013:5.4.3/TimedTextResourceIdMissing"]
        );
        assert!(codes(&none, &x, St2067_2Edition::V2020).is_empty());
        let other = doc("en", Some("00000000-0000-4000-8000-000000000001"), "");
        for ed in ALL {
            assert_eq!(
                codes(&other, &x, ed),
                [format!(
                    "ST2067-2:{}:5.4.3/TimedTextResourceIdMismatch",
                    ed.label()
                )]
            );
        }
    }

    #[test]
    fn root_language_must_be_the_single_tag() {
        let x = regxml("en", &[]);
        let fr = doc("fr", Some(RID), "");
        for ed in ALL {
            assert_eq!(
                codes(&fr, &x, ed),
                [format!(
                    "ST2067-2:{}:5.4.3/TimedTextRootLanguage",
                    ed.label()
                )]
            );
        }
        // Several languages: not decided here.
        assert!(codes(&fr, &regxml("en fr", &[]), St2067_2Edition::V2020).is_empty());
    }

    #[test]
    fn declared_languages_must_be_listed() {
        let fr_part = doc("en", Some(RID), r#"<p xml:lang="fr">x</p>"#);
        let region = doc("en", Some(RID), r#"<p xml:lang="en-GB">x</p>"#);
        for (ed, code) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.4.4/TimedTextLanguageNotListed",
            ),
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.4.4/TimedTextLanguageNotListed",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.4.4/TimedTextLanguageNotListed",
            ),
        ] {
            assert_eq!(codes(&fr_part, &regxml("en", &[]), ed), [code]);
            // Listed, or the same primary language: accepted (English,
            // listed but used by no text, is TimedTextListedLanguageUnused).
            assert_eq!(
                codes(&fr_part, &regxml("en fr-CA", &[]), ed),
                [format!(
                    "ST2067-2:{}:5.4.4/TimedTextListedLanguageUnused",
                    ed.label()
                )]
            );
            assert!(codes(&region, &regxml("en", &[]), ed).is_empty());
            // No list: nothing to compare (absence is a definition).
            assert!(codes(&fr_part, &regxml("", &[]), ed).is_empty());
            // With several tags the root counts too; with one it is
            // TimedTextRootLanguage's.
            let de = doc("de", Some(RID), "");
            assert_eq!(codes(&de, &regxml("en fr", &[]), ed), [code]);
            assert_eq!(
                codes(&de, &regxml("en", &[]), ed),
                [format!(
                    "ST2067-2:{}:5.4.3/TimedTextRootLanguage",
                    ed.label()
                )]
            );
            // An empty root xml:lang (several languages) is no language.
            assert!(codes(&doc("", Some(RID), ""), &regxml("en fr", &[]), ed).is_empty());
        }
    }

    /// §5.4.4, contested readings: a span in a language the list does not
    /// name, and a listed language no text is in. Warnings.
    #[test]
    fn span_languages_and_unused_listed_languages() {
        use crate::diagnostics::Severity;
        let check = |d: &str, tags: &str, ed| -> Vec<(String, Severity)> {
            check_timed_text_document(d.as_bytes(), &regxml(tags, &[]), Path::new("/tt.mxf"), ed)
                .into_iter()
                .map(|i| (i.code, i.severity))
                .filter(|(c, _)| !c.contains("/Ttml") && !c.starts_with("ST2052-1"))
                .collect()
        };
        let w = Severity::Warning;
        for (ed, span, unused) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.4.4/TimedTextSpanLanguageNotListed",
                "ST2067-2:2013:5.4.4/TimedTextListedLanguageUnused",
            ),
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.4.4/TimedTextSpanLanguageNotListed",
                "ST2067-2:2016:5.4.4/TimedTextListedLanguageUnused",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.4.4/TimedTextSpanLanguageNotListed",
                "ST2067-2:2020:5.4.4/TimedTextListedLanguageUnused",
            ),
        ] {
            let phrase = doc(
                "en",
                Some(RID),
                r#"<p>Hi <span xml:lang="fr-CA">salut</span></p>"#,
            );
            assert_eq!(check(&phrase, "en", ed), [(span.to_string(), w)]);
            // Listed: nothing; French is then used by the span's text.
            assert!(check(&phrase, "en,fr", ed).is_empty());
            // A span of a particular language only.
            let und = phrase.replace("fr-CA", "und");
            assert!(check(&und, "en", ed).is_empty());

            // English text only, English and French listed.
            let english = doc("en", Some(RID), "<p>x</p>");
            assert_eq!(check(&english, "en,fr", ed), [(unused.to_string(), w)]);
            assert!(check(&english, "en-GB", ed).is_empty());
            assert!(check(&english, "en,und", ed).is_empty());
            // The root language is inherited; one inner text in French
            // uses French.
            let both = doc(
                "en",
                Some(RID),
                r#"<div><p>x</p><p xml:lang="fr">y</p></div>"#,
            );
            assert!(check(&both, "en,fr", ed).is_empty());
            // An image div is content in its effective language: English
            // text and a French image use both.
            let image = doc(
                "en",
                Some(RID),
                r##"<div><p>x</p></div><div xml:lang="fr" smpte:backgroundImage="#i"/>"##,
            );
            assert!(check(&image, "en,fr", ed).is_empty());
            // A document with only images is checked too.
            let images = doc("en", Some(RID), r##"<div smpte:backgroundImage="#i"/>"##);
            assert_eq!(check(&images, "en,fr", ed), [(unused.to_string(), w)]);
            let french = doc("fr", Some(RID), r##"<div smpte:backgroundImage="#i"/>"##);
            assert!(check(&french, "fr", ed).is_empty(), "{french}");
            // Text or images of unknown or no particular language could be
            // in any listed language; a document without text is not
            // checked.
            for d in [
                doc("", Some(RID), "<p>x</p>"),
                doc("en", Some(RID), r#"<p xml:lang="mul">x</p>"#),
                doc("", Some(RID), r##"<div smpte:backgroundImage="#i"/>"##),
                doc("en", Some(RID), "<p> </p>"),
            ] {
                assert!(check(&d, "en,fr", ed).is_empty(), "{d}");
            }
            // A language the list lacks is reported, not the unused one.
            let german = doc("en", Some(RID), r#"<p xml:lang="de">x</p>"#);
            assert_eq!(
                check(&german, "en,fr", ed),
                [(
                    format!("ST2067-2:{}:5.4.4/TimedTextLanguageNotListed", ed.label()),
                    Severity::Error
                )]
            );
        }
    }

    #[test]
    fn resource_ids_are_rfc_4122_uuids() {
        let x = regxml("en", &[]);
        for ed in ALL {
            let code = format!("ST2067-2:{}:4.2/UuidNotRfc4122", ed.label());
            assert!(!codes(&doc("en", Some(RID), ""), &x, ed).contains(&code));
            // Variant 110x; the descriptor's ResourceID is RID, so the two
            // also differ.
            let bad = doc("en", Some("f11df682-3d2f-4b4a-c62f-e460b94bd366"), "");
            let found = codes(&bad, &x, ed);
            assert_eq!(found.iter().filter(|c| **c == code).count(), 1, "{found:?}");
            // The descriptor's ResourceID, version 0.
            let x0 = x.replace(RID, "f11df682-3d2f-0b4a-862f-e460b94bd366");
            let d0 = doc("en", Some("f11df682-3d2f-0b4a-862f-e460b94bd366"), "");
            assert_eq!(codes(&d0, &x0, ed), [code]);
        }
    }

    #[test]
    fn only_the_languages_of_the_content_are_compared() {
        let en = regxml("en", &[]);
        let head = |inner: &str| {
            doc("en", Some(RID), "").replace(
                "<head>",
                &format!("<head xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\">{inner}"),
            )
        };
        for ed in ALL {
            // The head: a title, a description, a copyright and foreign
            // metadata in other languages are not the essence's.
            for inner in [
                r#"<ttm:title xml:lang="fr">Titre</ttm:title>"#,
                r#"<ttm:desc xml:lang="de">Beschreibung</ttm:desc>"#,
                r#"<ttm:copyright xml:lang="ja">c</ttm:copyright>"#,
                r#"<metadata xml:lang="nl"><x:y xmlns:x="urn:x" xml:lang="sv">z</x:y></metadata>"#,
                r#"<styling xml:lang="it"><style xml:id="s" tts:color="red"/></styling>"#,
            ] {
                assert!(codes(&head(inner), &en, ed).is_empty(), "{inner}");
            }
            // und, zxx, mul and mis name no particular language, on the
            // content and, with several tags, on the root.
            for tag in ["und", "zxx", "mul", "mis", "UND", "zxx-Latn"] {
                let d = doc(
                    "en",
                    Some(RID),
                    &format!(r#"<div xml:lang="{tag}"><p>x</p></div>"#),
                );
                assert!(codes(&d, &en, ed).is_empty(), "{tag}");
                assert!(codes(&doc(tag, Some(RID), ""), &regxml("en fr", &[]), ed).is_empty());
            }
            // A phrase in another language within a paragraph is not read
            // as a language of the essence here; the span is reported for
            // review under its own rule, the br (no text) not at all.
            let phrase = doc(
                "en",
                Some(RID),
                r#"<p>He said <span xml:lang="fr">bonjour</span>.<br xml:lang="de"/></p>"#,
            );
            assert_eq!(
                codes(&phrase, &en, ed),
                [format!(
                    "ST2067-2:{}:5.4.4/TimedTextSpanLanguageNotListed",
                    ed.label()
                )]
            );
            // The body, a div and a p in another language are.
            let code = format!("ST2067-2:{}:5.4.4/TimedTextLanguageNotListed", ed.label());
            for body in [
                r#"<div xml:lang="fr"><p>x</p></div>"#,
                r#"<div><p xml:lang="fr">x</p></div>"#,
            ] {
                assert_eq!(
                    codes(&doc("en", Some(RID), body), &en, ed),
                    std::slice::from_ref(&code)
                );
            }
            let body =
                doc("en", Some(RID), "<p>x</p>").replace("<body ", r#"<body xml:lang="fr" "#);
            assert_eq!(codes(&body, &en, ed), [code]);
        }
    }

    /// The same check under ST 2067-2:2013 and :2016, named literally so
    /// the traceability scan sees a test for each edition.
    #[test]
    fn an_image_without_a_resource_is_reported_in_2013_and_2016() {
        let d = doc("en", Some(RID), r#"<div smpte:backgroundImage="a.png"/>"#);
        let x = regxml("en", &[]);
        assert_eq!(
            codes(&d, &x, St2067_2Edition::V2013),
            ["ST2067-2:2013:5.4.5/TimedTextImageResourceMissing"]
        );
        assert_eq!(
            codes(&d, &x, St2067_2Edition::V2016),
            ["ST2067-2:2016:5.4.5/TimedTextImageResourceMissing"]
        );
    }

    #[test]
    fn images_and_fonts_without_resources_are_reported() {
        let d = doc(
            "en",
            Some(RID),
            r#"<div smpte:backgroundImage="a.png"/><p tts:fontFamily="'Gill Sans'">x</p>"#,
        );
        let x = regxml("en", &[]);
        for ed in ALL {
            let l = ed.label();
            assert_eq!(
                codes(&d, &x, ed),
                [
                    format!("ST2067-2:{l}:5.4.5/TimedTextImageResourceMissing"),
                    format!("ST2067-2:{l}:5.4.6/TimedTextFontResourceMissing"),
                ]
            );
        }
    }

    #[test]
    fn a_font_resource_must_have_a_font_type_of_its_edition() {
        let font = type5(&NAMESPACE_FONT, "Arial");
        let d = doc("en", Some(RID), r#"<p tts:fontFamily="Arial">x</p>"#);
        let otf = regxml("en", &[(&font, "font/otf")]);
        assert!(codes(&d, &otf, St2067_2Edition::V2020).is_empty());
        assert_eq!(
            codes(&d, &otf, St2067_2Edition::V2016),
            ["ST2067-2:2016:5.4.6/TimedTextFontResourceMissing"]
        );
        let png = regxml("en", &[(&font, "image/png")]);
        assert_eq!(
            codes(&d, &png, St2067_2Edition::V2020),
            ["ST2067-2:2020:5.4.6/TimedTextFontResourceMissing"]
        );
    }

    #[test]
    fn a_document_not_in_utf8_is_reported() {
        let d = doc("en", Some(RID), "").replace("UTF-8", "ISO-8859-1");
        assert_eq!(
            codes(&d, &regxml("en", &[]), St2067_2Edition::V2016),
            ["ST2067-2:2016:4.3/XmlDocumentNotUtf8"]
        );
    }

    #[test]
    fn duplicate_image_resources_are_reported_in_2013_and_2016() {
        let img = type5(&NAMESPACE_URL, "a.png");
        let x = regxml("en", &[(&img, "image/png"), (&img, "image/png")]);
        for ed in [St2067_2Edition::V2013, St2067_2Edition::V2016] {
            let found = check_ancillary_resource_ids(&x, Path::new("/tt.mxf"), ed);
            assert_eq!(found.len(), 1);
            assert!(found[0].code.ends_with(":5.4.5/TimedTextImageUriDuplicate"));
        }
        assert!(
            check_ancillary_resource_ids(&x, Path::new("/tt.mxf"), St2067_2Edition::V2020)
                .is_empty()
        );
    }

    #[test]
    fn the_timing_follows_the_ttml_edition_the_core_edition_cites() {
        // A span of text alone in a seq container: TTML 1.0 (2013) makes
        // the span a time container whose text never ends; the later
        // TTML1 editions (2016, through IMSC 1.0) give it no duration.
        let doc = br#"<tt xmlns="http://www.w3.org/ns/ttml"><head/><body><div begin="1s" timeContainer="seq"><span>a</span></div></body></tt>"#;
        let x = regxml_with_streams(&[]);
        let open = |ed| {
            TimedTextDocument::read(doc, &x, ed)
                .timing()
                .unwrap()
                .open_ended
                .is_some()
        };
        assert!(open(St2067_2Edition::V2013));
        assert!(!open(St2067_2Edition::V2016));
    }

    /// The header metadata of a timed text Track File whose Ancillary
    /// Resources (id, MIME type) are carried in BodySIDs 16, 17, ….
    fn regxml_with_streams(resources: &[(&str, &str)]) -> String {
        let subs: String = resources
            .iter()
            .enumerate()
            .map(|(k, (id, mime))| {
                format!(
                    "<ns1:DCTimedTextResourceSubDescriptor>\
                     <ns2:AncillaryResourceID>urn:uuid:{id}</ns2:AncillaryResourceID>\
                     <ns2:MIMEType>{mime}</ns2:MIMEType>\
                     <ns2:EssenceStreamID>{}</ns2:EssenceStreamID>\
                     </ns1:DCTimedTextResourceSubDescriptor>",
                    16 + k
                )
            })
            .collect();
        format!(
            "<ns1:DCTimedTextDescriptor><ns2:ResourceID>urn:uuid:{RID}</ns2:ResourceID>{subs}\
             </ns1:DCTimedTextDescriptor>"
        )
    }

    #[test]
    fn image_resources_are_png_files_in_2013_and_2016() {
        let img = type5(&NAMESPACE_URL, "a.png");
        let x = regxml_with_streams(&[(&img, "image/png")]);
        let png = [(16, 0, png_with(&[]))];
        let jpeg = [(16, 0, vec![0xff, 0xd8, 0xff, 0xe0, 0, 0x10, b'J', b'F'])];
        let path = Path::new("/tt.mxf");
        // The signature alone; a palette image of 16 bits; another chunk
        // first; a 0-pixel wide image.
        let mut deep = png_with(&[]);
        deep[24..26].copy_from_slice(&[16, 3]);
        let mut first = png_with(&[]);
        first[12..16].copy_from_slice(b"gAMA");
        let mut empty = png_with(&[]);
        empty[16..20].copy_from_slice(&[0; 4]);
        for ed in [St2067_2Edition::V2013, St2067_2Edition::V2016] {
            assert!(formats(&x, &png, path, ed).is_empty());
            let found = formats(&x, &jpeg, path, ed);
            assert_eq!(found.len(), 1, "{found:#?}");
            assert!(found[0].code.ends_with(":5.4.5/TimedTextImageNotPng"));
            for bad in [
                PNG_SIGNATURE.to_vec(),
                deep.clone(),
                first.clone(),
                empty.clone(),
            ] {
                let found = formats(&x, &[(16, 0, bad)], path, ed);
                assert_eq!(found.len(), 1, "{found:#?}");
                assert!(found[0].code.ends_with(":5.4.5/TimedTextImageNotPng"));
            }
            // The whole file is read: a broken CRC, image data cut
            // short, a chunk after IEND.
            let good = png_with(&[]);
            let mut crc = good.clone();
            crc[32] ^= 1;
            let mut short = good[..good.len() - 12].to_vec();
            short.truncate(short.len() - 6);
            let mut tail = good.clone();
            tail.extend_from_slice(&good[good.len() - 12..]);
            // A field value of an ancillary chunk, and a pixel whose
            // palette index is past the palette.
            let time = png_with(&[(b"tIME", vec![7, 0xe2, 13, 1, 0, 0, 0])]);
            let index = crate::mxf::png::tests::png(
                [0, 0, 0, 1, 0, 0, 0, 1, 8, 3, 0, 0, 0],
                &[(b"PLTE", vec![0; 3])],
                &[0, 1],
            );
            for (bad, want) in [
                (crc, "CRC"),
                (short, "cut short"),
                (tail, "after its IEND"),
                (time, "with month 13"),
                (index, "palette index is past its 1 PLTE entries"),
            ] {
                let found = formats(&x, &[(16, 0, bad)], path, ed);
                assert_eq!(found.len(), 1, "{found:#?}");
                let detail = found[0].detail.as_deref().unwrap_or_default();
                assert!(detail.contains(want), "{detail}");
            }
            // A resource whose stream is not there, or is empty, is not
            // checked here.
            assert!(formats(&x, &[], path, ed).is_empty());
            assert!(formats(&x, &[(16, 0, vec![])], path, ed).is_empty());
            assert!(checks_resource_formats(&x, ed));
        }
        assert!(formats(&x, &jpeg, path, St2067_2Edition::V2020).is_empty());
        // 2020 reads images for their color space.
        assert!(checks_resource_formats(&x, St2067_2Edition::V2020));
        assert!(!checks_resource_formats(
            &regxml_with_streams(&[]),
            St2067_2Edition::V2016
        ));
    }

    /// A 1x1 8-bit RGB PNG: signature, IHDR, then `chunks` (type and
    /// data), IDAT and IEND, each with its CRC.
    fn png_with(chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        crate::mxf::png::tests::rgb1x1(chunks)
    }

    #[test]
    fn image_resources_declare_srgb_in_2020() {
        let img = type5(&NAMESPACE_URL, "a.png");
        let x = regxml_with_streams(&[(&img, "image/png")]);
        let path = Path::new("/tt.mxf");
        let words = |v: &[u32]| v.iter().flat_map(|w| w.to_be_bytes()).collect::<Vec<u8>>();
        let srgb_chrm = words(&SRGB_CHRM);
        let bt2020 = words(&[31270, 32900, 70800, 29200, 17000, 79700, 13100, 4600]);
        let codes = |png: Vec<u8>, ed| -> Vec<String> {
            formats(&x, &[(16, 0, png)], path, ed)
                .into_iter()
                .map(|i| i.code)
                .collect()
        };
        let v2020 = St2067_2Edition::V2020;
        // Nothing declared, sRGB, or the sRGB values: accepted.
        assert!(codes(png_with(&[]), v2020).is_empty());
        assert!(codes(png_with(&[(b"sRGB", vec![0])]), v2020).is_empty());
        assert!(codes(
            png_with(&[(b"gAMA", words(&[45455])), (b"cHRM", srgb_chrm.clone())]),
            v2020
        )
        .is_empty());
        // An sRGB chunk wins over the others.
        assert!(codes(
            png_with(&[(b"cHRM", bt2020.clone()), (b"sRGB", vec![0])]),
            v2020
        )
        .is_empty());
        // An ICC profile (iCCP) before IDAT: colour management uses the
        // profile, so cHRM and gAMA are not compared, whatever the order.
        let iccp = (b"iCCP", b"p\0\0".to_vec());
        assert!(codes(png_with(&[iccp.clone(), (b"cHRM", bt2020.clone())]), v2020).is_empty());
        assert!(codes(
            png_with(&[(b"gAMA", words(&[100000])), iccp.clone()]),
            v2020
        )
        .is_empty());
        // BT.2020 primaries, or linear gamma.
        let want = ["ST2067-2:2020:5.4.5/TimedTextImageNotSrgb"];
        assert_eq!(codes(png_with(&[(b"cHRM", bt2020.clone())]), v2020), want);
        assert_eq!(codes(png_with(&[(b"gAMA", words(&[100000]))]), v2020), want);
        // A chunk after IDAT is not read; 2016 has no such requirement.
        let mut late = png_with(&[]);
        late.extend_from_slice(&[0, 0, 0, 4]);
        late.extend_from_slice(b"gAMA");
        late.extend_from_slice(&words(&[100000]));
        assert!(codes(late, v2020).is_empty());
        assert!(!codes(
            png_with(&[(b"gAMA", words(&[100000]))]),
            St2067_2Edition::V2016
        )
        .iter()
        .any(|c| c.ends_with("NotSrgb")));
        // A chunk that runs past what was read ends the walk.
        let mut cut = png_with(&[(b"cHRM", bt2020)]);
        cut.truncate(40);
        assert!(codes(cut, v2020).is_empty());
    }

    /// Hostile: 100 000 Generic Stream partitions of 1 GiB each, three
    /// resources. Only the streams of the resources the edition judges are
    /// read, each only as far as its check needs.
    #[test]
    fn resources_are_read_only_as_far_as_their_check_needs() {
        let img = type5(&NAMESPACE_URL, "a.png");
        let font = type5(&NAMESPACE_FONT, "Arial");
        let x = regxml_with_streams(&[
            (&img, "image/png"),
            (&font, "font/otf"),
            (&img, "text/plain"),
        ]);
        let streams: Vec<(u32, u64, u64)> = (0..100_000u32)
            .map(|k| (16 + k, u64::from(k) << 30, 1 << 30))
            .collect();
        for (ed, want) in [
            (St2067_2Edition::V2013, vec![(0, PNG_READ_LIMIT as usize)]),
            (St2067_2Edition::V2016, vec![(0, PNG_READ_LIMIT as usize)]),
            (St2067_2Edition::V2020, vec![(0, 64 * 1024), (1, 4)]),
        ] {
            let mut reads = Vec::new();
            let found = check_ancillary_resource_formats(
                &x,
                &streams,
                &mut |i, n| {
                    reads.push((i, n));
                    Some(vec![0; n])
                },
                None,
                Path::new("/tt.mxf"),
                ed,
            );
            assert_eq!(reads, want, "{ed:?}");
            let total: usize = reads.iter().map(|(_, n)| n).sum();
            assert!(total <= PNG_READ_LIMIT as usize + 4);
            // Zeros are neither PNG nor OpenType files.
            assert!(!found.is_empty());
        }
    }

    #[test]
    fn font_resources_are_opentype_files_in_2020() {
        let font = type5(&NAMESPACE_FONT, "Arial");
        let path = Path::new("/tt.mxf");
        for mime in ["font/otf", "application/x-font-opentype"] {
            let x = regxml_with_streams(&[(&font, mime)]);
            // 'true' is only a "should not" in ISO/IEC 14496-22.
            for head in [&b"OTTO"[..], &[0, 1, 0, 0][..], &b"ttcf"[..], &b"true"[..]] {
                let ok = [(16, 0, head.to_vec())];
                assert!(formats(&x, &ok, path, St2067_2Edition::V2020).is_empty());
            }
            let woff = [(16, 0, b"wOFF\0\x01\0\0".to_vec())];
            let found = formats(&x, &woff, path, St2067_2Edition::V2020);
            assert_eq!(found.len(), 1, "{found:#?}");
            assert!(found[0].code.ends_with(":5.4.6/TimedTextFontNotOpenType"));
            for ed in [St2067_2Edition::V2013, St2067_2Edition::V2016] {
                assert!(formats(&x, &woff, path, ed).is_empty());
            }
        }
    }

    #[test]
    fn resource_fields_are_paired_within_their_sub_descriptor() {
        let img = type5(&NAMESPACE_URL, "a.png");
        let font = type5(&NAMESPACE_FONT, "Arial");
        // The font resource has no MIMEType; the image's must not shift onto it.
        let x = format!(
            "<ns1:DCTimedTextDescriptor><ns2:ResourceID>urn:uuid:{RID}</ns2:ResourceID>\
             <ns2:RFC5646LanguageTagList>en</ns2:RFC5646LanguageTagList>\
             <ns1:DCTimedTextResourceSubDescriptor><ns2:AncillaryResourceID>urn:uuid:{font}</ns2:AncillaryResourceID></ns1:DCTimedTextResourceSubDescriptor>\
             <ns1:DCTimedTextResourceSubDescriptor><ns2:AncillaryResourceID>urn:uuid:{img}</ns2:AncillaryResourceID>\
             <ns2:MIMEType>image/png</ns2:MIMEType></ns1:DCTimedTextResourceSubDescriptor>\
             </ns1:DCTimedTextDescriptor>"
        );
        assert_eq!(
            ancillary_resources(&x),
            [
                (font.clone(), None),
                (img.clone(), Some("image/png".to_string()))
            ]
        );
        let d = doc(
            "en",
            Some(RID),
            r#"<div smpte:backgroundImage="a.png"/><p tts:fontFamily="Arial">x</p>"#,
        );
        assert_eq!(
            codes(&d, &x, St2067_2Edition::V2016),
            ["ST2067-2:2016:5.4.6/TimedTextFontResourceMissing"]
        );
    }

    #[test]
    fn quoted_names_are_family_names_and_emoji_is_generic_in_2020_only() {
        assert_eq!(
            named_families(
                r#""serif", serif, 'default', monospace"#,
                St2067_2Edition::V2016
            ),
            ["serif", "default"]
        );
        assert_eq!(named_families("emoji", St2067_2Edition::V2013), ["emoji"]);
        assert_eq!(named_families("emoji", St2067_2Edition::V2016), ["emoji"]);
        assert!(named_families("emoji", St2067_2Edition::V2020).is_empty());
    }

    #[test]
    fn the_root_language_is_compared_by_primary_subtag() {
        let d = doc("en-US", Some(RID), "");
        for ed in ALL {
            assert!(codes(&d, &regxml("en", &[]), ed).is_empty(), "{ed:?}");
            assert!(codes(&d, &regxml("EN-gb", &[]), ed).is_empty(), "{ed:?}");
        }
        assert_eq!(
            codes(
                &doc("fr-CA", Some(RID), ""),
                &regxml("en-CA", &[]),
                St2067_2Edition::V2020
            ),
            ["ST2067-2:2020:5.4.3/TimedTextRootLanguage"]
        );
    }

    // ── §5.4.2: IMSC (1.0 in 2016, 1.1 in 2020) ──────────────────────────

    /// A document with `tt_attrs` on its tt element and `body`.
    fn imsc(tt_attrs: &str, body: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttp="http://www.w3.org/ns/ttml#parameter" xmlns:tts="http://www.w3.org/ns/ttml#styling" xml:lang="en" {tt_attrs}>
<head><metadata><TimedTextResourceID xmlns="http://www.smpte-ra.org/schemas/2067-2/2013">urn:uuid:{RID}</TimedTextResourceID></metadata></head><body>{body}</body></tt>"#
        )
    }

    fn imsc_codes(d: &str, x: &str, ed: St2067_2Edition) -> Vec<String> {
        codes(d, x, ed)
            .into_iter()
            .filter(|c| c.contains("Imsc"))
            .collect()
    }

    #[test]
    fn imsc_parameters_are_checked_from_2016() {
        let x = regxml("en", &[]);
        let good = imsc(
            r#"ttp:timeBase="media" ttp:frameRate="24" ttp:tickRate="10000000" tts:extent="1920px 1080px""#,
            r#"<div><p begin="00:00:01:12" end="20000000t" tts:origin="10px 10px">x</p></div>"#,
        );
        let prohibited = imsc(
            r#"ttp:timeBase="smpte" ttp:dropMode="dropNTSC" ttp:frameRate="30""#,
            r#"<p begin="00:00:01:12">x</p>"#,
        );
        let missing = imsc(
            "",
            r#"<p begin="12f" end="40t" tts:origin="10px 10px">x</p>"#,
        );
        for (ed, not_allowed, needed) in [
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.4.2/TimedTextImscProhibitedParameter",
                "ST2067-2:2016:5.4.2/TimedTextImscParameterMissing",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.4.2/TimedTextImscProhibitedParameter",
                "ST2067-2:2020:5.4.2/TimedTextImscParameterMissing",
            ),
        ] {
            assert!(imsc_codes(&good, &x, ed).is_empty(), "{ed:?}");
            assert_eq!(imsc_codes(&prohibited, &x, ed), [not_allowed]);
            assert_eq!(imsc_codes(&missing, &x, ed), [needed]);
        }
    }

    /// 2013 requires SMPTE-TT, not IMSC.
    #[test]
    fn imsc_is_not_applied_in_2013() {
        let x = regxml("en", &[]);
        let prohibited = imsc(r#"ttp:timeBase="smpte""#, r#"<p begin="12f">x</p>"#);
        assert!(imsc_codes(&prohibited, &x, St2067_2Edition::V2013).is_empty());
    }

    #[test]
    fn imsc_image_profile_documents_hold_no_text() {
        let image = |designator: &str| {
            regxml("en", &[]).replace(
                "<ns2:RFC5646LanguageTagList>",
                &format!(
                    "<ns2:NamespaceURI>{designator}</ns2:NamespaceURI><ns2:RFC5646LanguageTagList>"
                ),
            )
        };
        let text = imsc("", "<div><p>x<br/></p></div>");
        let images = imsc("", "<div/>");
        for (ed, designator, code) in [
            (
                St2067_2Edition::V2016,
                "http://www.w3.org/ns/ttml/profile/imsc1/image",
                "ST2067-2:2016:5.4.2/TimedTextImscImageProfileText",
            ),
            (
                St2067_2Edition::V2020,
                "http://www.w3.org/ns/ttml/profile/imsc1.1/image",
                "ST2067-2:2020:5.4.2/TimedTextImscImageProfileText",
            ),
            // An IMSC 1.0 Image Profile document is an IMSC 1.1 one too.
            (
                St2067_2Edition::V2020,
                "http://www.w3.org/ns/ttml/profile/imsc1/image",
                "ST2067-2:2020:5.4.2/TimedTextImscImageProfileText",
            ),
        ] {
            assert_eq!(imsc_codes(&text, &image(designator), ed), [code]);
            // The detail names the designator the descriptor has.
            let detail = check_timed_text_document(
                text.as_bytes(),
                &image(designator),
                Path::new("/tt.mxf"),
                ed,
            )
            .into_iter()
            .find(|i| i.code == code)
            .and_then(|i| i.detail)
            .unwrap_or_default();
            assert!(
                detail.ends_with(&format!("NamespaceURI {designator}")),
                "{detail}"
            );
            assert!(imsc_codes(&images, &image(designator), ed).is_empty());
            let text_profile = designator.replace("image", "text");
            assert!(imsc_codes(&text, &image(&text_profile), ed).is_empty());
        }
    }

    #[test]
    fn time_metrics_and_pixel_lengths_are_recognised() {
        assert_eq!(time_metric("00:00:01:12"), Some('f'));
        assert_eq!(time_metric("00:00:01:12.1"), Some('f'));
        assert_eq!(time_metric("12.5f"), Some('f'));
        assert_eq!(time_metric("40t"), Some('t'));
        assert_eq!(time_metric("00:00:01.500"), None);
        assert_eq!(time_metric("1.5s"), None);
        assert_eq!(time_metric("t"), None);
        assert!(has_px("10px -2.5px"));
        assert!(!has_px("10% 80%"));
        assert!(!has_px("px"));
    }

    /// The finding codes of `d` under `ed`, against a descriptor with one
    /// language tag, en.
    fn wf_codes(d: &str, ed: St2067_2Edition) -> Vec<String> {
        codes(d, &regxml("en", &[]), ed)
    }

    /// covers: ST2067-2:2013:5.4.2/TimedTextDocumentNotWellFormed,
    /// IMSC1:1.0:4/DocumentNotWellFormed, IMSC1:1.1:7.1/DocumentNotWellFormed
    #[test]
    fn a_document_that_is_not_well_formed_is_reported_once() {
        let ok = doc("en", Some(RID), "<div><p>Hello</p></div>");
        let with = |body: &str| doc("en", Some(RID), body);
        let broken = [
            // Mismatched and missing end tags.
            with("<div><p>Hello</span></div>"),
            ok.replace("</tt>", ""),
            // A second root, text outside the root.
            format!("{ok}<tt/>"),
            format!("{ok}stray"),
            // A duplicate or unquoted attribute, a '<' in a value.
            with(r#"<div><p begin="1s" begin="2s">Hi</p></div>"#),
            with("<div><p begin=1s>Hi</p></div>"),
            with(r#"<div><p tts:color="a<b">Hi</p></div>"#),
            // A bare '&', an undeclared entity, a bad character reference.
            with("<div><p>Tom & Jerry</p></div>"),
            with("<div><p>&nbsp;</p></div>"),
            with(r#"<div><p tts:color="&nbsp;">Hi</p></div>"#),
            with("<div><p>&#1;</p></div>"),
            // A character XML does not allow, and '--' in a comment.
            with("<div><p>a\u{1}b</p></div>"),
            with("<div><!-- a -- b --><p>Hi</p></div>"),
            // No root element at all.
            r#"<?xml version="1.0" encoding="UTF-8"?>"#.to_string(),
            // An XML declaration that is not the very first thing, or twice;
            // a reserved processing instruction target; a declaration
            // without a version.
            format!(" {ok}"),
            ok.replacen("<tt ", "<?xml version=\"1.0\"?>\n<tt ", 1),
            with("<div><?XML x?><p>Hi</p></div>"),
            ok.replacen(r#"version="1.0" "#, "", 1),
            // ']]>' in text; a no-break space (not XML white space) after
            // the root.
            with("<div><p>a ]]> b</p></div>"),
            format!("{ok}\u{a0}"),
            // Two document type declarations, or one in lower case.
            ok.replacen("<tt ", "<!DOCTYPE tt>\n<!DOCTYPE tt>\n<tt ", 1),
            ok.replacen("<tt ", "<!doctype tt>\n<tt ", 1),
            // No white space between attributes; names that are not XML
            // names (element, attribute, processing instruction target,
            // declared entity).
            with(r#"<div><p begin="1s"end="2s">Hi</p></div>"#),
            with("<div><1p>Hi</1p></div>"),
            with(r#"<div><p a×b="x">Hi</p></div>"#),
            with("<div><?1pi x?><p>Hi</p></div>"),
            ok.replacen("<tt ", "<!DOCTYPE tt [<!ENTITY 1x \"y\">]>\n<tt ", 1),
        ];
        for ed in ALL {
            assert!(wf_codes(&ok, ed).is_empty(), "{ed:?}");
            let want = match ed {
                St2067_2Edition::V2013 => "ST2067-2:2013:5.4.2/TimedTextDocumentNotWellFormed",
                St2067_2Edition::V2016 => "IMSC1:1.0:4/DocumentNotWellFormed",
                St2067_2Edition::V2020 => "IMSC1:1.1:7.1/DocumentNotWellFormed",
            };
            for d in &broken {
                assert_eq!(wf_codes(d, ed), [want], "{ed:?}: {d}");
            }
        }
        // The finding says what did not run, and where the reader stopped.
        let issues = check_timed_text_document(
            broken[0].as_bytes(),
            &regxml("en", &[]),
            Path::new("/tt.mxf"),
            St2067_2Edition::V2020,
        );
        assert!(
            issues[0].message.contains("could not run"),
            "{}",
            issues[0].message
        );
        let detail = issues[0].detail.as_deref().unwrap_or_default();
        assert!(detail.contains("line 3, column "), "{detail}");
        // The language finding a broken document would have had is not
        // made from half a document.
        let fr = doc("fr", None, "<div><p>Bonjour</span></div>");
        assert_eq!(
            wf_codes(&fr, St2067_2Edition::V2020),
            ["IMSC1:1.1:7.1/DocumentNotWellFormed"]
        );
    }

    /// covers: IMSC1:1.1:7.1/EntityDeclaredOrReferenced
    #[test]
    fn entities_are_reported_under_imsc_1_1_only() {
        let doctype = |d: String, decl: &str| d.replace("<tt ", &format!("{decl}\n<tt "));
        let internal = "<!DOCTYPE tt [<!ENTITY nbsp \"&#160;\">]>";
        let declared = doctype(doc("en", None, "<div><p>a&nbsp;b</p></div>"), internal);
        let only_declared = doctype(doc("en", None, "<div><p>ab</p></div>"), internal);
        // An external subset may declare what the document uses.
        let external = doctype(
            doc("en", None, "<div><p tts:color=\"&c;\">ab</p></div>"),
            "<!DOCTYPE tt SYSTEM \"tt.dtd\">",
        );
        // Predefined entities, character references and a bare DOCTYPE.
        let plain = doctype(
            doc(
                "en",
                None,
                "<div><p tts:color=\"&quot;\">a &amp; b&#160;&#xA0;</p></div>",
            ),
            "<!DOCTYPE tt>",
        );
        let resource_id_only = |codes: Vec<String>| {
            codes
                .iter()
                .all(|c| c.ends_with("/TimedTextResourceIdMissing"))
        };
        for d in [&declared, &only_declared, &external] {
            assert_eq!(
                wf_codes(d, St2067_2Edition::V2020),
                ["IMSC1:1.1:7.1/EntityDeclaredOrReferenced"],
                "{d}"
            );
            assert!(wf_codes(d, St2067_2Edition::V2016).is_empty(), "{d}");
            assert!(resource_id_only(wf_codes(d, St2067_2Edition::V2013)), "{d}");
        }
        for ed in ALL {
            assert!(resource_id_only(wf_codes(&plain, ed)), "{ed:?}");
        }
        let issues = check_timed_text_document(
            declared.as_bytes(),
            &regxml("en", &[]),
            Path::new("/tt.mxf"),
            St2067_2Edition::V2020,
        );
        assert_eq!(issues[0].severity, crate::diagnostics::Severity::Warning);
        let detail = issues[0].detail.as_deref().unwrap_or_default();
        assert!(
            detail.contains("<!ENTITY nbsp>") && detail.contains("&nbsp;"),
            "{detail}"
        );
    }

    #[test]
    fn names_follow_the_xml_name_productions() {
        // Valid: an emoji (#x10000-#xEFFFF), U+3001, U+203F and a
        // combining acute accent after e (decomposed é).
        for name in ["😀", "a、", "x‿y", "e\u{301}", "tt:p", "_a-b.c·d", "\u{C0}"] {
            assert!(xml_name(name), "{name}");
        }
        // Invalid: empty; a digit, '-', '.', U+B7 or a combining mark
        // first; U+D7 and U+F7; white space; U+2000; '&' and ';'.
        for name in [
            "",
            "1a",
            "-a",
            ".a",
            "\u{B7}a",
            "\u{301}e",
            "a×",
            "a÷",
            "a b",
            "a\u{2000}",
            "a&",
            "a;",
        ] {
            assert!(!xml_name(name), "{name}");
        }
        // Documents with such names are well-formed.
        let d = doc(
            "en",
            None,
            "<div><p>&😀;&a、;&x‿y;&e\u{301};</p><p x‿y=\"1\">Hi</p></div>",
        )
        .replacen(
            "<tt ",
            "<!DOCTYPE tt [<!ENTITY 😀 \"a\"><!ENTITY a、 \"b\"><!ENTITY x‿y \"c\"><!ENTITY e\u{301} \"d\">]>\n<tt ",
            1,
        );
        let read = read_document(&d, St2067_2Edition::V2020, None);
        assert!(read.is_ok(), "{read:?}");
        // White space around '=', single quotes, a byte order mark, a
        // standalone declaration, an xml-stylesheet instruction.
        let d = format!(
            "\u{feff}{}",
            doc(
                "en",
                None,
                "<div><p begin = '1s'>Hi</p><?xml-stylesheet x?></div>"
            )
            .replacen("UTF-8\"", "UTF-8\" standalone='yes'", 1)
        );
        assert!(wf_codes(&d, St2067_2Edition::V2020)
            .iter()
            .all(|c| !c.ends_with("NotWellFormed")));
    }

    #[test]
    fn the_internal_subset_is_read_past_comments_and_literals() {
        let with = |subset: &str| {
            doc("en", None, "<div><p>ab</p></div>").replacen(
                "<tt ",
                &format!("<!DOCTYPE tt [{subset}]>\n<tt "),
                1,
            )
        };
        let ed = St2067_2Edition::V2020;
        // A commented-out declaration is none.
        let commented = with("<!-- <!ENTITY x \"y\"> -->");
        assert!(wf_codes(&commented, ed)
            .iter()
            .all(|c| c.ends_with("/TimedTextResourceIdMissing")));
        // A declaration inside an entity value is not one either.
        let d = read_document(&with("<!ENTITY a \"<!ENTITY b 'c'>\">"), ed, None).unwrap();
        assert_eq!(
            d.entities.iter().map(String::as_str).collect::<Vec<_>>(),
            ["<!ENTITY a>"]
        );
        // A parameter entity reference is recorded, and may declare what
        // the document references.
        let pe = with("<!ENTITY % p SYSTEM \"p.ent\"> %p;").replace("<p>ab</p>", "<p>&q;</p>");
        let d = read_document(&pe, ed, None).unwrap();
        assert!(d.entities.contains("%p;"), "{:?}", d.entities);
        assert!(d.entities.contains("<!ENTITY % p>"), "{:?}", d.entities);
        assert!(d.entities.contains("&q;"), "{:?}", d.entities);
        // A '[' in the system literal does not open the subset.
        let d = read_document(
            &doc("en", None, "<div><p>&q;</p></div>").replacen(
                "<tt ",
                "<!DOCTYPE tt SYSTEM \"a[1].dtd\">\n<tt ",
                1,
            ),
            ed,
            None,
        )
        .unwrap();
        assert!(d.entities.contains("&q;"));
    }

    #[test]
    fn image_elements_reference_images_in_2020() {
        let d = doc(
            "en",
            None,
            r##"<div><image src="a.png" type="image/png"/></div><div><image src="#x"/></div><div><image src="DATA:image/png;base64,AA=="/></div>"##,
        );
        let a: BTreeSet<String> = [type5(&NAMESPACE_URL, "a.png")].into();
        assert_eq!(
            referenced_images(d.as_bytes(), "", St2067_2Edition::V2020).map(|d| d.ids),
            Some(a)
        );
        // TTML1 has no image element.
        assert_eq!(
            referenced_images(d.as_bytes(), "", St2067_2Edition::V2016).map(|d| d.ids),
            Some(BTreeSet::new())
        );
        // ST 2067-2 §5.4.5 asks for its Ancillary Resource too.
        assert_eq!(
            wf_codes(&d, St2067_2Edition::V2020),
            ["ST2067-2:2020:5.4.5/TimedTextImageResourceMissing"]
        );
    }

    #[test]
    fn images_the_document_shows_are_png_under_imsc_1_1() {
        let img = type5(&NAMESPACE_URL, "a.png");
        let other = type5(&NAMESPACE_URL, "b.png");
        let x = regxml_with_streams(&[(&img, "image/png"), (&other, "image/png")]);
        let path = Path::new("/tt.mxf");
        let jpeg = vec![0xff, 0xd8, 0xff, 0xe0, 0, 0x10, b'J', b'F'];
        let shown: BTreeSet<String> = [img.clone()].into();
        let streams = [(16, 0, jpeg.clone()), (17, 100, jpeg)];
        let ed = St2067_2Edition::V2020;
        let found = formats_of(&x, &streams, Some(&shown), path, ed);
        let codes: Vec<&str> = found.iter().map(|i| i.code.as_str()).collect();
        assert_eq!(codes, ["IMSC1:1.1:9.4.5.1/ImageNotPng"]);
        // Only the image the document shows.
        let detail = found[0].detail.as_deref().unwrap_or_default();
        assert!(
            detail.contains(&img) && !detail.contains(&other),
            "{detail}"
        );
        // A broken IHDR too.
        let mut first = png_with(&[]);
        first[12..16].copy_from_slice(b"gAMA");
        let found = formats_of(&x, &[(16, 0, first)], Some(&shown), path, ed);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].code.ends_with("/ImageNotPng"));
        // A PNG passes; without the document's images nothing is checked.
        let png = [(16, 0, png_with(&[]))];
        assert!(formats_of(&x, &png, Some(&shown), path, ed).is_empty());
        assert!(formats_of(&x, &streams, None, path, ed).is_empty());
        // Under 2016 ST 2067-2 reports every image resource, once.
        let found = formats_of(&x, &streams, Some(&shown), path, St2067_2Edition::V2016);
        let codes: Vec<&str> = found.iter().map(|i| i.code.as_str()).collect();
        assert_eq!(codes, ["ST2067-2:2016:5.4.5/TimedTextImageNotPng"]);
    }

    /// covers: IMSC1:1.0:8.3/ImagePixelsNotSquare, IMSC1:1.1:9.3/ImagePixelsNotSquare
    #[test]
    fn images_the_document_shows_have_square_pixels() {
        let img = type5(&NAMESPACE_URL, "a.png");
        let x = regxml_with_streams(&[(&img, "image/png")]);
        let path = Path::new("/tt.mxf");
        let shown: BTreeSet<String> = [img.clone()].into();
        let phys = |x: u32, y: u32| {
            let mut d = x.to_be_bytes().to_vec();
            d.extend_from_slice(&y.to_be_bytes());
            d.push(1);
            vec![(16, 0, png_with(&[(b"pHYs", d)]))]
        };
        for (ed, want) in [
            (St2067_2Edition::V2016, "IMSC1:1.0:8.3/ImagePixelsNotSquare"),
            (St2067_2Edition::V2020, "IMSC1:1.1:9.3/ImagePixelsNotSquare"),
        ] {
            assert!(checks_resource_formats(&x, ed));
            let found = formats_of(&x, &phys(2835, 3780), Some(&shown), path, ed);
            let codes: Vec<&str> = found.iter().map(|i| i.code.as_str()).collect();
            assert_eq!(codes, [want], "{ed:?}");
            let detail = found[0].detail.as_deref().unwrap_or_default();
            assert!(
                detail.contains("2835 pixels per metre across and 3780 down"),
                "{detail}"
            );
            assert!(formats_of(&x, &phys(2835, 2835), Some(&shown), path, ed).is_empty());
            let plain = [(16, 0, png_with(&[]))];
            assert!(formats_of(&x, &plain, Some(&shown), path, ed).is_empty());
            // An image the document does not show is not IMSC's.
            assert!(formats_of(&x, &phys(1, 2), None, path, ed).is_empty());
        }
        // 2013 cites SMPTE-TT, not IMSC.
        let v2013 = St2067_2Edition::V2013;
        assert!(formats_of(&x, &phys(1, 2), Some(&shown), path, v2013).is_empty());
        // The ids of the images a document shows.
        let d = doc(
            "en",
            None,
            r##"<div smpte:backgroundImage="a.png"/><div smpte:backgroundImage="#embedded"/>"##,
        );
        assert_eq!(
            referenced_images(d.as_bytes(), "", St2067_2Edition::V2020).map(|d| d.ids),
            Some(shown.clone())
        );
        assert_eq!(
            referenced_images(d.as_bytes(), "", v2013).map(|d| d.ids),
            None
        );
        assert_eq!(
            referenced_images(b"<tt><p></tt>", "", St2067_2Edition::V2020).map(|d| d.ids),
            None
        );
    }

    /// covers: IMSC1:1.0:8.3/BackgroundImageSize, IMSC1:1.1:9.4.5.1/BackgroundImageSize, IMSC1:1.1:9.4.4/ImageElementExtent
    #[test]
    fn images_have_the_size_the_document_gives_them() {
        let img = type5(&NAMESPACE_URL, "a.png");
        let path = Path::new("/tt.mxf");
        // A 1 by 1 PNG.
        let streams = [(16, 0, png_with(&[]))];
        let meta: Vec<(u32, u64, u64)> = vec![(16, 0, streams[0].2.len() as u64)];
        let check = |designator: &str, layout: &str, body: &str, ed| {
            let x = regxml_with_streams(&[(&img, "image/png")]).replace(
                "</ns1:DCTimedTextDescriptor>",
                &format!(
                    "<ns2:NamespaceURI>{designator}</ns2:NamespaceURI></ns1:DCTimedTextDescriptor>"
                ),
            );
            let d = attrs_doc(r#"tts:extent="640px 480px""#, layout, body);
            let images = referenced_images(d.as_bytes(), &x, ed);
            check_ancillary_resource_formats(
                &x,
                &meta,
                &mut |i, n| Some(streams[i].2[..n].to_vec()),
                images.as_ref(),
                path,
                ed,
            )
            .into_iter()
            .map(|i| (i.code, i.detail.unwrap_or_default()))
            .collect::<Vec<_>>()
        };
        let region = |e: &str| format!(r#"<region xml:id="r1" tts:extent="{e}"/>"#);
        let div = r#"<div region="r1" smpte:backgroundImage="a.png"/>"#;
        use St2067_2Edition::{V2013, V2016, V2020};
        for (ed, designator, code) in [
            (V2016, IMAGE_1_0, "IMSC1:1.0:8.3/BackgroundImageSize"),
            (V2020, IMAGE_1_1, "IMSC1:1.1:9.4.5.1/BackgroundImageSize"),
        ] {
            let found = check(designator, &region("2px 1px"), div, ed);
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].0, code);
            assert!(found[0].1.contains("is 1 by 1 pixels"), "{}", found[0].1);
            assert!(found[0].1.contains("gives 2 by 1"), "{}", found[0].1);
            assert!(check(designator, &region("1px 1px"), div, ed).is_empty());
            // Not in px: not compared (ImageProfileRegionExtent).
            assert!(check(designator, &region("10% 10%"), div, ed).is_empty());
            // Only under the Image Profile.
            let text = designator.replace("/image", "/text");
            assert!(check(&text, &region("2px 1px"), div, ed).is_empty());
        }
        assert!(check(IMAGE_1_0, &region("2px 1px"), div, V2013).is_empty());
        // Many mismatches: the first few shown, the rest counted.
        let many = div.repeat(8);
        let found = check(IMAGE_1_0, &region("2px 1px"), &many, V2016);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            found[0].1.matches("is 1 by 1 pixels").count(),
            ttml_imsc::MAX_PLACES
        );
        assert!(
            found[0].1.ends_with("(and 3 more; 8 in all)"),
            "{}",
            found[0].1
        );
        // The image element (1.1).
        let image = |e: &str| {
            format!(
                r#"<div region="r1"><image src="a.png" type="image/png" tts:extent="{e}"/></div>"#
            )
        };
        let found = check(IMAGE_1_1, &region("3px 1px"), &image("3px 1px"), V2020);
        let codes: Vec<&str> = found.iter().map(|(c, _)| c.as_str()).collect();
        assert_eq!(codes, ["IMSC1:1.1:9.4.4/ImageElementExtent"]);
        assert!(check(IMAGE_1_1, &region("1px 1px"), &image("1px 1px"), V2020).is_empty());
        // In percentages of the 640 by 480 root container.
        let pct = image(&format!("{}% {}%", 100.0 / 640.0, 100.0 / 480.0));
        assert!(check(IMAGE_1_1, &region("1px 1px"), &pct, V2020).is_empty());
        assert!(checks_resource_formats(
            &regxml_with_streams(&[(&img, "image/png")]),
            V2020
        ));
    }

    /// smpte:backgroundImage is read in the SMPTE-TT namespace
    /// (ST 2052-1:2010 Table 3, IMSC 1.0 §6.3, IMSC 1.1 §7.3) and in no
    /// other.
    #[test]
    fn background_images_are_read_in_the_smpte_tt_namespace() {
        let with_ns = |ns: &str| {
            format!(
                r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:smpte="{ns}" xml:lang="en"><body><div smpte:backgroundImage="a.png"/></body></tt>"#
            )
        };
        let ids =
            |d: &str| referenced_images(d.as_bytes(), "", St2067_2Edition::V2020).map(|d| d.ids);
        let right = with_ns("http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt");
        assert_eq!(ids(&right).map(|s| s.len()), Some(1));
        let wrong = with_ns("http://www.smpte-ra.org/schemas/2052-1/2010/smpte");
        assert_eq!(ids(&wrong), Some(BTreeSet::new()));
        // Missing resource for the image, in an Image Profile document.
        let x = named(IMAGE_1_1);
        assert!(codes(&right, &x, St2067_2Edition::V2020)
            .contains(&"ST2067-2:2020:5.4.5/TimedTextImageResourceMissing".to_string()));
        assert!(!codes(&wrong, &x, St2067_2Edition::V2020)
            .contains(&"ST2067-2:2020:5.4.5/TimedTextImageResourceMissing".to_string()));
    }

    // ── IMSC attribute checks (IMSC 1.0 under 2016, 1.1 under 2020) ──────

    const TEXT_1_0: &str = "http://www.w3.org/ns/ttml/profile/imsc1/text";
    const IMAGE_1_0: &str = "http://www.w3.org/ns/ttml/profile/imsc1/image";
    const TEXT_1_1: &str = "http://www.w3.org/ns/ttml/profile/imsc1.1/text";
    const IMAGE_1_1: &str = "http://www.w3.org/ns/ttml/profile/imsc1.1/image";

    /// A descriptor naming `designator`.
    fn named(designator: &str) -> String {
        regxml("en", &[]).replace(
            "<ns2:RFC5646LanguageTagList>",
            &format!(
                "<ns2:NamespaceURI>{designator}</ns2:NamespaceURI><ns2:RFC5646LanguageTagList>"
            ),
        )
    }

    /// `d` with a ttp:profile naming the IMSC `designator` on tt, as IMSC
    /// 1.0 §6.9 recommends, unless it signals its profile already.
    fn profiled(d: String, designator: &str) -> String {
        // A Text Profile document sets the line height of its paragraphs
        // (IMSC 1.0 §7.4, 1.1 §8.4.6), on body unless it does already.
        let d = if designator.ends_with("/text") && !d.contains("tts:lineHeight") {
            d.replacen("<body", "<body tts:lineHeight=\"125%\"", 1)
        } else {
            d
        };
        if d.contains("ttp:profile") || !designator.contains("/ns/ttml/profile/imsc1") {
            return d;
        }
        d.replacen(
            r#" xml:lang="en" "#,
            &format!(r#" xml:lang="en" ttp:profile="{designator}" "#),
            1,
        )
    }

    /// A timed document with `tt_attrs` on tt, `layout` in head and `body`
    /// in a timed body, with the IMSC, EBU-TT and SMPTE-TT namespaces.
    fn attrs_doc(tt_attrs: &str, layout: &str, body: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttp="http://www.w3.org/ns/ttml#parameter" xmlns:tts="http://www.w3.org/ns/ttml#styling" xmlns:ittp="http://www.w3.org/ns/ttml/profile/imsc1#parameter" xmlns:itts="http://www.w3.org/ns/ttml/profile/imsc1#styling" xmlns:ebutts="urn:ebu:tt:style" xmlns:ttm="http://www.w3.org/ns/ttml#metadata" xmlns:ittm="http://www.w3.org/ns/ttml/profile/imsc1#metadata" xmlns:ebuttm="urn:ebu:tt:metadata" xmlns:smpte="http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt" xml:lang="en" {tt_attrs}>
<head><metadata><TimedTextResourceID xmlns="http://www.smpte-ra.org/schemas/2067-2/2013">urn:uuid:{RID}</TimedTextResourceID></metadata><layout>{layout}</layout></head>
<body begin="0s" end="10s">{body}</body></tt>"#
        )
    }

    /// The IMSC1 codes of a document.
    fn imsc1_codes(d: &str, x: &str, ed: St2067_2Edition) -> Vec<String> {
        codes(d, x, ed)
            .into_iter()
            .filter(|c| c.starts_with("IMSC1:"))
            .collect()
    }

    #[test]
    fn a_document_within_the_attribute_rules_is_accepted() {
        let d = attrs_doc(
            r#"ittp:aspectRatio="16 9" ittp:progressivelyDecodable="false" ttp:cellResolution="32 15" ttp:profile="http://www.w3.org/ns/ttml/profile/imsc1/text""#,
            r#"<region xml:id="r1" tts:origin="10% 80%" tts:extent="80% 10%" itts:forcedDisplay="true" ebutts:linePadding="0.5c"/>"#,
            r#"<div><p region="r1" tts:fontSize="80%" tts:lineHeight="125%" tts:textOutline="black 5%" tts:fontFamily="Arial,proportionalSansSerif">x<span>y</span><br/></p></div>"#,
        );
        let font = type5(&NAMESPACE_FONT, "Arial");
        for (ed, designator) in [
            (St2067_2Edition::V2016, TEXT_1_0),
            (St2067_2Edition::V2020, TEXT_1_0),
            (St2067_2Edition::V2020, TEXT_1_1),
        ] {
            let x = named(designator).replace(
                "</ns1:DCTimedTextDescriptor>",
                &format!("<ns1:DCTimedTextResourceSubDescriptor><ns2:AncillaryResourceID>urn:uuid:{font}</ns2:AncillaryResourceID><ns2:MIMEType>application/x-font-opentype</ns2:MIMEType></ns1:DCTimedTextResourceSubDescriptor></ns1:DCTimedTextDescriptor>"),
            );
            assert!(
                codes(&d, &x, ed).is_empty(),
                "{ed:?} {designator}: {:?}",
                codes(&d, &x, ed)
            );
        }
    }

    /// ST 2067-2:2013 cites SMPTE-TT, so none of the IMSC rules apply.
    #[test]
    fn the_attribute_rules_are_not_applied_in_2013() {
        let d = attrs_doc(
            r#"ittp:aspectRatio="16:9""#,
            r#"<region xml:id="r1"/>"#,
            r#"<div><div><p tts:fontSize="1c" tts:origin="-1em 0%">x</p></div></div>"#,
        );
        assert!(imsc1_codes(&d, &named(TEXT_1_0), St2067_2Edition::V2013).is_empty());
        assert!(imsc1_codes(&d, &named(IMAGE_1_0), St2067_2Edition::V2013).is_empty());
    }

    /// One case per rule and edition: the code each reports, exactly.
    #[test]
    fn each_attribute_rule_is_reported_under_its_edition() {
        use St2067_2Edition::{V2016, V2020};
        let p = |a: &str| format!(r#"<div><p {a}>x</p></div>"#);
        let s = |b: &str| b.to_string();
        // (edition, designator, tt attributes, layout, body, codes)
        type Case<'a> = (
            St2067_2Edition,
            &'a str,
            &'a str,
            &'a str,
            String,
            &'a [&'a str],
        );
        let cases: Vec<Case> = vec![
            (
                V2016,
                TEXT_1_0,
                r#"ittp:aspectRatio="4 0""#,
                "",
                p(""),
                &["IMSC1:1.0:6.7.1/AspectRatioInvalid"],
            ),
            (
                V2020,
                TEXT_1_1,
                r#"ittp:aspectRatio="16:9""#,
                "",
                p(""),
                &["IMSC1:1.1:7.8.1/AspectRatioInvalid"],
            ),
            (
                V2016,
                TEXT_1_0,
                r#"ittp:progressivelyDecodable="TRUE""#,
                "",
                p(""),
                &["IMSC1:1.0:6.7.2/ProgressivelyDecodableInvalid"],
            ),
            (
                V2020,
                TEXT_1_1,
                r#"ittp:progressivelyDecodable="1""#,
                "",
                p(""),
                &["IMSC1:1.1:7.8.2/ProgressivelyDecodableInvalid"],
            ),
            (
                V2016,
                TEXT_1_0,
                "",
                "",
                p(r#"itts:forcedDisplay="True""#),
                &["IMSC1:1.0:6.7.3/ForcedDisplayInvalid"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"itts:forcedDisplay="yes""#),
                &["IMSC1:1.1:7.8.3/ForcedDisplayInvalid"],
            ),
            // IMSC 1.0 has no ittp:activeArea, itts:fillLineGap or
            // ttp:displayAspectRatio.
            (
                V2016,
                TEXT_1_0,
                r#"ittp:activeArea="0% 0% 120% 10%" ittp:aspectRatio="4 3" ttp:displayAspectRatio="4 3""#,
                "",
                p(r#"itts:fillLineGap="1""#),
                &[],
            ),
            (
                V2020,
                TEXT_1_1,
                r#"ittp:activeArea="0% 0% 120% 10%""#,
                "",
                p(""),
                &["IMSC1:1.1:7.8.5/ActiveAreaInvalid"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"itts:fillLineGap="1""#),
                &["IMSC1:1.1:7.8.6/FillLineGapInvalid"],
            ),
            (
                V2020,
                TEXT_1_1,
                r#"ittp:aspectRatio="4 3" ttp:displayAspectRatio="4 3""#,
                "",
                p(""),
                &["IMSC1:1.1:7.12.4/AspectRatioWithDisplayAspectRatio"],
            ),
            // c units: outside linePadding an error; without
            // ttp:cellResolution an IMSC 1.0 warning.
            (
                V2016,
                TEXT_1_0,
                r#"ttp:cellResolution="32 15""#,
                "",
                p(r#"tts:fontSize="1c""#),
                &["IMSC1:1.0:6.11/CellUnitsOutsideLinePadding"],
            ),
            (
                V2016,
                TEXT_1_0,
                "",
                "",
                p(r#"ebutts:linePadding="0.5c""#),
                &["IMSC1:1.0:6.11/CellResolutionMissing"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:fontSize="1c" ebutts:linePadding="0.5c""#),
                &["IMSC1:1.1:7.12.8/CellUnitsOutsideLinePadding"],
            ),
            // Negative lengths: none in IMSC 1.0 (either profile); IMSC 1.1
            // allows them in textShadow (Text) and disparity.
            (
                V2016,
                TEXT_1_0,
                "",
                "",
                p(r#"tts:padding="-5%""#),
                &["IMSC1:1.0:6.11/NegativeLength"],
            ),
            (
                V2016,
                IMAGE_1_0,
                "",
                "",
                s(r#"<div tts:origin="-5px 0px"/>"#),
                &["IMSC1:1.0:6.11/NegativeLength"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:padding="-5%" tts:textShadow="-1% 1%" tts:disparity="-1%""#),
                &["IMSC1:1.1:8.4.5/NegativeLength"],
            ),
            (V2020, TEXT_1_1, "", "", p(r#"tts:padding="-0%""#), &[]),
            (
                V2020,
                IMAGE_1_1,
                "",
                "",
                s(r#"<div tts:origin="-5px 0px" tts:disparity="-1%"/>"#),
                &["IMSC1:1.1:9.4.3/ImageProfileNegativeLength"],
            ),
            // Origin and position (Text Profile).
            (
                V2016,
                TEXT_1_0,
                "",
                "",
                p(r#"tts:origin="1em 1em""#),
                &["IMSC1:1.0:7.4/OriginUnits"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:origin="10rw 10%""#),
                &["IMSC1:1.1:8.4.7/OriginUnits"],
            ),
            // auto, the initial value, has no units to judge.
            (V2016, TEXT_1_0, "", "", p(r#"tts:origin=" auto ""#), &[]),
            (V2020, TEXT_1_1, "", "", p(r#"tts:origin="auto""#), &[]),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:origin="auto 10%""#),
                &["IMSC1:1.1:8.4.7/OriginUnits"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:origin="10% 10%" tts:position="center""#),
                &["IMSC1:1.1:8.4.7/OriginWithPosition"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:position="left 2em top 10%""#),
                &["IMSC1:1.1:8.4.8/PositionUnits"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:position="10rh 10%""#),
                &["IMSC1:1.1:7.12.9/RootContainerUnitsWrongAxis"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                r#"<region xml:id="r1" tts:extent="80% 10rw"/>"#,
                p(""),
                &["IMSC1:1.1:7.12.9/RootContainerUnitsWrongAxis"],
            ),
            // Each part of tts:extent on its own axis, also next to a
            // keyword.
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:extent="fitContent 10rw""#),
                &["IMSC1:1.1:7.12.9/RootContainerUnitsWrongAxis"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:extent="10rh auto""#),
                &["IMSC1:1.1:7.12.9/RootContainerUnitsWrongAxis"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:extent="10rw fitContent""#),
                &[],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:textShadow="1% 1% rgb(1,2,3), 1% 1%, 1% 1%, 1% 1%, 1% 1%""#),
                &["IMSC1:1.1:8.4.11/TextShadowTooMany"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:textShadow="1% 1% rgb(1,2,3), 1% 1%, 1% 1%, 1% 1%""#),
                &[],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:fontFamily="monospaceSerif, proportionalSansSerif""#),
                &["IMSC1:1.1:8.4.4/FontFamilyWhiteSpace"],
            ),
            // Region extents.
            (
                V2016,
                TEXT_1_0,
                "",
                r#"<region xml:id="r1"/>"#,
                p(""),
                &["IMSC1:1.0:7.4/RegionExtent"],
            ),
            (
                V2016,
                TEXT_1_0,
                "",
                r#"<region xml:id="r1" tts:extent="10rw 10rh"/>"#,
                p(""),
                &["IMSC1:1.0:7.4/RegionExtent"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                r#"<region xml:id="r1" tts:extent="auto"/>"#,
                p(""),
                &["IMSC1:1.1:8.4.2/RegionExtent"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                r#"<region xml:id="r1" tts:extent="80rw 10rh"/>"#,
                p(""),
                &[],
            ),
            (
                V2016,
                IMAGE_1_0,
                r#"tts:extent="1920px 1080px""#,
                r#"<region xml:id="r1" tts:extent="50% 10px"/>"#,
                s("<div/>"),
                &["IMSC1:1.0:8.4/ImageProfileRegionExtent"],
            ),
            (
                V2020,
                IMAGE_1_1,
                "",
                r#"<region xml:id="r1"/>"#,
                s("<div/>"),
                &["IMSC1:1.1:9.4.2/ImageProfileRegionExtent"],
            ),
            // Text Profile documents use no images.
            (
                V2016,
                TEXT_1_0,
                "",
                "",
                s(r##"<div smpte:backgroundImage="#i1"/>"##),
                &["IMSC1:1.0:7.4/TextProfileImage"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                s(
                    r#"<div><smpte:image imagetype="PNG" encoding="Base64">AAAA</smpte:image></div>"#,
                ),
                &["IMSC1:1.1:6/TextProfileImage"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                s(
                    r#"<div><image src="data:image/png;base64,AAAA" type="image/png" tts:extent="1px 1px"/></div>"#,
                ),
                &["IMSC1:1.1:6/TextProfileImage"],
            ),
            // The TTML2 image element is not IMSC 1.0 vocabulary.
            (
                V2016,
                TEXT_1_0,
                "",
                "",
                s(r#"<div><image src="data:," type="image/png" tts:extent="1px 1px"/></div>"#),
                &[],
            ),
            // Anamorphic font sizes and blurred outlines: the IMSC 1.0 Text
            // Profile, all of IMSC 1.1.
            (
                V2016,
                TEXT_1_0,
                "",
                "",
                p(r#"tts:fontSize="80% 100%""#),
                &["IMSC1:1.0:7.4/AnamorphicFontSize"],
            ),
            (
                V2016,
                TEXT_1_0,
                "",
                "",
                p(r#"tts:fontSize="80%" tts:textOutline="black 5%""#),
                &[],
            ),
            // TTML1 D.1.32 and D.1.89: two lengths are anamorphic even when
            // equal (also when written differently), and a blur radius of
            // zero is still a blur radius.
            (
                V2016,
                TEXT_1_0,
                "",
                "",
                p(r#"tts:fontSize="80% 80%" tts:textOutline="black 5% 0%""#),
                &[
                    "IMSC1:1.0:7.4/AnamorphicFontSize",
                    "IMSC1:1.0:7.4/BlurredTextOutline",
                ],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:fontSize="40% 40.0%""#),
                &["IMSC1:1.1:6/AnamorphicFontSize"],
            ),
            (
                V2020,
                IMAGE_1_1,
                "",
                "",
                s(r#"<div tts:fontSize="80% 100%"/>"#),
                &["IMSC1:1.1:6/AnamorphicFontSize"],
            ),
            (
                V2016,
                TEXT_1_0,
                "",
                "",
                p(r#"tts:textOutline="black 5% 2%""#),
                &["IMSC1:1.0:7.4/BlurredTextOutline"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:textOutline="rgb(0,0,0) 5% 2%""#),
                &["IMSC1:1.1:6/BlurredTextOutline"],
            ),
            // Image Profile structure.
            (
                V2016,
                IMAGE_1_0,
                "",
                "",
                s("<div><div/></div>"),
                &["IMSC1:1.0:8.4/ImageProfileNestedDiv"],
            ),
            (
                V2020,
                IMAGE_1_1,
                "",
                "",
                s("<div><div/></div>"),
                &["IMSC1:1.1:6/ImageProfileNestedDiv"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                s("<div><div><p>x</p></div></div>"),
                &[],
            ),
            (
                V2016,
                IMAGE_1_0,
                "",
                "",
                s(r#"<div smpte:backgroundImageVertical="top"/>"#),
                &["IMSC1:1.0:8.4/BackgroundImageHorizontalVertical"],
            ),
            (
                V2020,
                IMAGE_1_1,
                "",
                "",
                s(r#"<div smpte:backgroundImageHorizontal="left"/>"#),
                &["IMSC1:1.1:9.4.5.2/BackgroundImageHorizontalVertical"],
            ),
            (
                V2016,
                IMAGE_1_0,
                "",
                "",
                s(
                    r#"<div><smpte:image imagetype="PNG" encoding="Base64">AAAA</smpte:image></div>"#,
                ),
                &["IMSC1:1.0:8.4/SmpteImageElement"],
            ),
            (
                V2020,
                IMAGE_1_1,
                "",
                "",
                s(
                    r#"<div><smpte:image imagetype="PNG" encoding="Base64">AAAA</smpte:image></div>"#,
                ),
                &["IMSC1:1.1:9.4.5.3/SmpteImageElement"],
            ),
            // Text styling in an Image Profile document.
            (
                V2016,
                IMAGE_1_0,
                "",
                "",
                s(r#"<div tts:color="red" tts:fontStyle="italic" tts:fontSize="1px 2px"/>"#),
                &["IMSC1:1.0:8.4/ImageProfileProhibitedFeature"],
            ),
            (
                V2020,
                IMAGE_1_1,
                "",
                "",
                s(r#"<div tts:position="center" tts:textShadow="1px 1px"/>"#),
                &["IMSC1:1.1:6/ImageProfileProhibitedFeature"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:color="red" tts:position="center""#),
                &[],
            ),
            // The document's own signalling names the other profile.
            (
                V2016,
                TEXT_1_0,
                r#"ttp:profile="http://www.w3.org/ns/ttml/profile/imsc1/image""#,
                "",
                p(""),
                &["IMSC1:1.0:6.9/ProfileSignalling"],
            ),
            (
                V2020,
                TEXT_1_1,
                r#"ttp:contentProfiles="http://www.w3.org/ns/ttml/profile/imsc1.1/image""#,
                "",
                p(""),
                &["IMSC1:1.1:7.9.1/ProfileSignalling"],
            ),
            // ittm:altText outside metadata, and with an element inside.
            (
                V2016,
                TEXT_1_0,
                "",
                "",
                s(r#"<div><ittm:altText>a</ittm:altText><p>x</p></div>"#),
                &["IMSC1:1.0:6.7.4/AltTextInvalid"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                s(
                    r#"<div><metadata><ittm:altText ittm:x="1">a<ttm:desc/></ittm:altText></metadata><p>x</p></div>"#,
                ),
                &["IMSC1:1.1:7.8.4/AltTextInvalid"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                s(
                    r#"<div><metadata><ittm:altText xml:space="preserve" foo:x="1" xmlns:foo="urn:foo">a</ittm:altText></metadata><p>x</p></div>"#,
                ),
                &[],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                s(
                    r#"<div><metadata><ittm:altText>a</ittm:altText><ttm:item name="altText">a</ttm:item></metadata><p>x</p></div>"#,
                ),
                &["IMSC1:1.1:7.12.2/AltTextWithAltTextItem"],
            ),
            // Background images and image elements without text.
            (
                V2016,
                IMAGE_1_0,
                "",
                "",
                s(r##"<div smpte:backgroundImage="#i1"/>"##),
                &["IMSC1:1.0:8.3/BackgroundImageAltTextMissing"],
            ),
            (
                V2016,
                IMAGE_1_0,
                "",
                "",
                s(
                    r##"<div smpte:backgroundImage="#i1"><metadata><ittm:altText>a</ittm:altText></metadata></div>"##,
                ),
                &[],
            ),
            (
                V2020,
                IMAGE_1_1,
                "",
                "",
                s(
                    r##"<div smpte:backgroundImage="#i1"/><div smpte:backgroundImage="#i2"><metadata><ttm:item name="altText">a</ttm:item></metadata></div>"##,
                ),
                &["IMSC1:1.1:9.4.5.1/BackgroundImageAltTextMissing"],
            ),
            (
                V2020,
                IMAGE_1_1,
                "",
                "",
                s(r##"<div><image src="#a" type="image/png" tts:extent="1px 1px"/></div>"##),
                &["IMSC1:1.1:9.4.4/ImageAltTextMissing"],
            ),
            // The image element in an IMSC 1.1 Image Profile document.
            (
                V2020,
                IMAGE_1_1,
                "",
                r##"<image src="#a" type="image/png" tts:extent="1px 1px"/>"##,
                s(r#"<div/>"#),
                &["IMSC1:1.1:9.4.4/ImageElementParent"],
            ),
            (
                V2020,
                IMAGE_1_1,
                "",
                "",
                s(
                    r##"<div><metadata><ttm:item name="altText">a</ttm:item></metadata><image src="#a" type="image/png" tts:extent="1px 1px"/><image src="#b" type="image/png" tts:extent="1px 1px"/></div>"##,
                ),
                &["IMSC1:1.1:9.4.4/ImageElementMultiple"],
            ),
            (
                V2020,
                IMAGE_1_1,
                "",
                "",
                s(
                    r##"<div><metadata><ttm:item name="altText">a</ttm:item></metadata><image tts:extent="1px 1px"/></div>"##,
                ),
                &[
                    "IMSC1:1.1:9.4.4/ImageElementMissingSrc",
                    "IMSC1:1.1:9.4.4/ImageElementMissingType",
                ],
            ),
            (
                V2020,
                IMAGE_1_1,
                "",
                "",
                s(
                    r##"<div smpte:backgroundImage="#i"><metadata><ttm:item name="altText">a</ttm:item></metadata><image src="#a" type="image/png" tts:extent="1px 1px"/></div>"##,
                ),
                &["IMSC1:1.1:9.4.5.1/BackgroundImageWithImage"],
            ),
            // An image element without tts:extent, and one not that of
            // its region.
            (
                V2020,
                IMAGE_1_1,
                r#"tts:extent="640px 480px""#,
                r#"<region xml:id="r1" tts:extent="20px 10px"/>"#,
                s(
                    r##"<div region="r1" begin="0s" end="1s"><metadata><ttm:item name="altText">a</ttm:item></metadata><image src="#a" type="image/png"/></div><div region="r1" begin="1s" end="2s"><metadata><ttm:item name="altText">a</ttm:item></metadata><image src="#a" type="image/png" tts:extent="21px 10px"/></div><div region="r1" begin="2s" end="3s"><metadata><ttm:item name="altText">a</ttm:item></metadata><image src="#a" type="image/png" tts:extent="20px 10px"/></div>"##,
                ),
                &["IMSC1:1.1:9.4.4/ImageElementExtent"],
            ),
            // Computed style values and region geometry.
            (
                V2016,
                TEXT_1_0,
                "",
                r#"<region xml:id="r1" tts:origin="50% 80%" tts:extent="60% 10%"/>"#,
                p(""),
                &["IMSC1:1.0:6.8.2/RegionOutsideRootContainer"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                r#"<region xml:id="r1" tts:position="center" tts:extent="101% 10%"/>"#,
                p(""),
                &["IMSC1:1.1:7.12.1.2/RegionOutsideRootContainer"],
            ),
            (
                V2016,
                TEXT_1_0,
                "",
                "",
                p(r#"tts:lineHeight="normal""#),
                &["IMSC1:1.0:7.4/LineHeightNormal"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                p(r#"tts:lineHeight="normal""#),
                &["IMSC1:1.1:8.4.6/ParagraphLineHeight"],
            ),
            (
                V2016,
                TEXT_1_0,
                "",
                "",
                s(r#"<div><p><span tts:textOutline="black 20%">x</span></p></div>"#),
                &["IMSC1:1.0:7.4/TextOutlineTooThick"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                s(r#"<div><p tts:textOutline="10%"><span tts:fontSize="50%">x</span></p></div>"#),
                &["IMSC1:1.1:8.4.10/TextOutlineTooThick"],
            ),
            (
                V2020,
                TEXT_1_1,
                "",
                "",
                s(
                    r#"<div><p><span tts:ruby="container" tts:rubyAlign="end"><span tts:ruby="base">x</span><span tts:ruby="text">y</span></span></p></div>"#,
                ),
                &["IMSC1:1.1:8.4.9/RubyAlignValue"],
            ),
            // Marked progressively decodable: timing in head and below p,
            // and a reference to a later element.
            (
                V2016,
                TEXT_1_0,
                r#"ittp:progressivelyDecodable="true""#,
                "",
                s(r#"<div><p>x<span begin="0s">y</span></p></div>"#),
                &["IMSC1:1.0:6.7.2/NotProgressivelyDecodable"],
            ),
            (
                V2020,
                TEXT_1_1,
                r#"ittp:progressivelyDecodable="true""#,
                "",
                s(r#"<div><p style="later">x</p><p xml:id="later">y</p></div>"#),
                &["IMSC1:1.1:7.8.2/NotProgressivelyDecodable"],
            ),
            (
                V2020,
                TEXT_1_1,
                r#"ittp:progressivelyDecodable="false""#,
                "",
                s(
                    r#"<div><p style="later">x<span begin="0s">y</span></p><p xml:id="later">y</p></div>"#,
                ),
                &[],
            ),
            // A descriptor naming another profile: only the common rules.
            (
                V2020,
                "http://example.com/superset",
                "",
                r#"<region xml:id="r1"/>"#,
                s("<div><div/></div>"),
                &[],
            ),
        ];
        for (ed, designator, tt_attrs, layout, body, expected) in cases {
            let d = profiled(attrs_doc(tt_attrs, layout, &body), designator);
            assert_eq!(
                imsc1_codes(&d, &named(designator), ed),
                expected,
                "{ed:?} {designator} {tt_attrs} {layout} {body}"
            );
        }
    }

    /// The rules on the intermediate synchronic documents: overlapping and
    /// too many presented regions (1.0 §6.8.2, §6.8.3; 1.1 §7.12.1.2,
    /// §7.12.1.3), the divs of a region under the Image Profile (1.0
    /// §8.2.2, 1.1 §9.2.2), and the order of progressive decodability (1.0
    /// §6.7.2, 1.1 §7.8.2).
    #[test]
    fn intermediate_synchronic_documents() {
        use St2067_2Edition::{V2016, V2020};
        let text = |ed: St2067_2Edition, tt: &str, layout: &str, body: &str| -> Vec<String> {
            let designator = if ed == V2016 { TEXT_1_0 } else { TEXT_1_1 };
            let d = profiled(attrs_doc(tt, layout, body), designator);
            imsc1_codes(&d, &named(designator), ed)
        };
        let region = |id: &str, x: u32, w: u32, extra: &str| {
            format!(r#"<region xml:id="{id}" tts:origin="{x}% 0%" tts:extent="{w}% 50%" {extra}/>"#)
        };
        let black = r#"tts:backgroundColor="black""#;
        let p = |region: &str, b: u32, e: u32| {
            format!(r#"<p region="{region}" begin="{b}s" end="{e}s">x</p>"#)
        };
        let overlap = |ed| match ed {
            V2016 => vec!["IMSC1:1.0:6.8.2/PresentedRegionsOverlap".to_string()],
            _ => vec!["IMSC1:1.1:7.12.1.2/PresentedRegionsOverlap".to_string()],
        };
        let many = |ed| match ed {
            V2016 => vec!["IMSC1:1.0:6.8.3/TooManyPresentedRegions".to_string()],
            _ => vec!["IMSC1:1.1:7.12.1.3/TooManyPresentedRegions".to_string()],
        };
        let none: Vec<String> = Vec::new();
        for ed in [V2016, V2020] {
            // Two regions with a background, from 0% to 60% and from 40%
            // to 100% across: presented all the time, they overlap.
            let two = |a: &str, b: &str| region("r1", 0, 60, a) + &region("r2", 40, 60, b);
            assert_eq!(text(ed, "", &two(black, black), ""), overlap(ed), "{ed:?}");
            // A background shown only with content, or transparent.
            let when = r#"tts:backgroundColor="black" tts:showBackground="whenActive""#;
            assert_eq!(text(ed, "", &two(when, when), ""), none, "{ed:?}");
            let clear = r#"tts:backgroundColor="rgba(0,0,0,0)""#;
            assert_eq!(text(ed, "", &two(clear, black), ""), none, "{ed:?}");
            // Not presented: display none, visibility hidden, opacity 0.
            for hidden in [
                r#"tts:display="none""#,
                r#"tts:visibility="hidden""#,
                r#"tts:opacity="0.0""#,
            ] {
                let a = format!("{black} {hidden}");
                assert_eq!(text(ed, "", &two(&a, black), ""), none, "{ed:?} {hidden}");
            }
            // Regions active at different times.
            let timed = |b: u32, e: u32| format!(r#"{black} begin="{b}s" end="{e}s""#);
            assert_eq!(text(ed, "", &two(&timed(0, 2), &timed(2, 4)), ""), none);
            assert_eq!(
                text(ed, "", &two(&timed(0, 3), &timed(2, 4)), ""),
                overlap(ed)
            );
            // A set child may change the region: not counted.
            let animated = two(black, black).replacen(
                "/>",
                r#"><set begin="1s" end="2s" tts:display="none"/></region>"#,
                1,
            );
            assert_eq!(text(ed, "", &animated, ""), none, "{ed:?}");
            // A background through a referenced style.
            let designator = if ed == V2016 { TEXT_1_0 } else { TEXT_1_1 };
            let d = profiled(attrs_doc("", &two(r#"style="s1""#, black), ""), designator)
                .replacen(
                    "<layout>",
                    r##"<styling><style xml:id="s1" tts:backgroundColor="#000000"/></styling><layout>"##,
                    1,
                );
            assert_eq!(
                imsc1_codes(&d, &named(designator), ed),
                overlap(ed),
                "{ed:?}"
            );
            // Regions that only touch.
            let touching = region("r1", 0, 50, black) + &region("r2", 50, 50, black);
            assert_eq!(text(ed, "", &touching, ""), none, "{ed:?}");
            // Content flowed into both at once, or one after the other.
            assert_eq!(
                text(ed, "", &two("", ""), &(p("r1", 0, 2) + &p("r2", 1, 3))),
                overlap(ed)
            );
            assert_eq!(
                text(ed, "", &two("", ""), &(p("r1", 0, 2) + &p("r2", 2, 3))),
                none
            );
            // Content in a div that names the region, and in a p that names
            // another than its div: the latter is in no region.
            let body = format!(
                r#"<div region="r1" begin="0s" end="2s"><p>x</p><p region="r2">y</p></div>{}"#,
                p("r2", 5, 6)
            );
            assert_eq!(text(ed, "", &two("", ""), &body), none, "{ed:?}");
            // An empty paragraph shows nothing; a br is content.
            let br = r#"<p region="r1"/><p region="r2"><br/></p>"#;
            assert_eq!(text(ed, "", &two(black, ""), br), overlap(ed));
            let empty = r#"<p region="r2"></p>"#;
            assert_eq!(text(ed, "", &two(black, ""), empty), none);
            // Lengths in px: compared once the root container is known.
            let px = r#"<region xml:id="r1" tts:origin="0px 0px" tts:extent="100px 100px" tts:backgroundColor="black"/><region xml:id="r2" tts:origin="50% 0%" tts:extent="50% 50%" tts:backgroundColor="black"/>"#;
            assert_eq!(text(ed, "", px, ""), none, "{ed:?}");
            assert_eq!(text(ed, r#"tts:extent="100px 100px""#, px, ""), overlap(ed));
            assert_eq!(text(ed, r#"tts:extent="400px 100px""#, px, ""), none);

            // Five regions with a background, side by side.
            let five: String = (0..5)
                .map(|i| region(&format!("r{i}"), i * 20, 20, black))
                .collect();
            assert_eq!(text(ed, "", &five, ""), many(ed), "{ed:?}");
            let four: String = (0..4)
                .map(|i| region(&format!("r{i}"), i * 20, 20, black))
                .collect();
            assert_eq!(text(ed, "", &four, ""), none, "{ed:?}");
            // Five regions, content in each, at once or not.
            let bare: String = (0..5)
                .map(|i| region(&format!("r{i}"), i * 20, 20, ""))
                .collect();
            let at_once: String = (0..5).map(|i| p(&format!("r{i}"), 0, 2)).collect();
            assert_eq!(text(ed, "", &bare, &at_once), many(ed), "{ed:?}");
            let in_turn: String = (0..5).map(|i| p(&format!("r{i}"), i, i + 1)).collect();
            assert_eq!(text(ed, "", &bare, &in_turn), none, "{ed:?}");

            // Progressive decodability: the second paragraph is shown
            // before the first.
            let pd = r#"ittp:progressivelyDecodable="true""#;
            let one = region("r1", 0, 100, "");
            let late = p("r1", 2, 3) + &p("r1", 0, 1);
            let code = match ed {
                V2016 => "IMSC1:1.0:6.7.2/NotProgressivelyDecodable",
                _ => "IMSC1:1.1:7.8.2/NotProgressivelyDecodable",
            };
            assert_eq!(text(ed, pd, &one, &late), [code], "{ed:?}");
            assert_eq!(text(ed, "", &one, &late), none, "{ed:?}");
            let ordered = p("r1", 0, 1) + &p("r1", 2, 3);
            assert_eq!(text(ed, pd, &one, &ordered), none, "{ed:?}");
            // A later paragraph shown while an earlier one goes on.
            let within = p("r1", 0, 5) + &p("r1", 1, 2);
            assert_eq!(text(ed, pd, &one, &within), none, "{ed:?}");
            // A first paragraph that shows nothing (in no region) does
            // not count for A.
            let lost = r#"<p region="r9" begin="2s" end="3s">x</p>"#.to_string() + &p("r1", 0, 1);
            assert_eq!(text(ed, pd, &one, &lost), none, "{ed:?}");
        }

        // An initial element (IMSC 1.1) gives every region a background.
        let initial = r#"<styling><initial tts:backgroundColor="black"/></styling><layout>"#;
        let two = region("r1", 0, 60, "") + &region("r2", 40, 60, "");
        let d = profiled(attrs_doc("", &two, ""), TEXT_1_1).replace("<layout>", initial);
        assert_eq!(imsc1_codes(&d, &named(TEXT_1_1), V2020), overlap(V2020));
        // An inline region: the documents are not worked out.
        let body = r#"<div><region xml:id="i1" tts:extent="50% 50%"/><p>x</p></div>"#;
        let d = profiled(attrs_doc("", &region("r1", 0, 100, black), body), TEXT_1_1);
        assert!(!imsc1_codes(&d, &named(TEXT_1_1), V2020)
            .iter()
            .any(|c| c.contains("PresentedRegions")));

        // Image Profile: two divs in one region at once.
        let image = |ed: St2067_2Edition, body: &str| -> Vec<String> {
            let designator = if ed == V2016 { IMAGE_1_0 } else { IMAGE_1_1 };
            let layout = r#"<region xml:id="r1" tts:origin="0px 0px" tts:extent="20px 10px"/><region xml:id="r2" tts:origin="0px 20px" tts:extent="20px 10px"/>"#;
            let d = profiled(
                attrs_doc(r#"tts:extent="640px 480px""#, layout, body),
                designator,
            );
            imsc1_codes(&d, &named(designator), ed)
        };
        let div = |region: &str, b: u32, e: u32| {
            format!(
                r##"<div region="{region}" begin="{b}s" end="{e}s" smpte:backgroundImage="#i"><metadata><ittm:altText>a</ittm:altText></metadata></div>"##
            )
        };
        let divs = |ed| match ed {
            V2016 => vec!["IMSC1:1.0:8.2.2/ImageProfileRegionDivs".to_string()],
            _ => vec!["IMSC1:1.1:9.2.2/ImageProfileRegionDivs".to_string()],
        };
        for ed in [V2016, V2020] {
            assert_eq!(
                image(ed, &(div("r1", 0, 2) + &div("r1", 1, 3))),
                divs(ed),
                "{ed:?}"
            );
            assert_eq!(
                image(ed, &(div("r1", 0, 2) + &div("r1", 2, 3))),
                none,
                "{ed:?}"
            );
            assert_eq!(
                image(ed, &(div("r1", 0, 2) + &div("r2", 1, 3))),
                none,
                "{ed:?}"
            );
        }
        // A div that holds the image div shows no image itself (and is a
        // nested div).
        let nested = format!(r#"<div region="r1">{}</div>"#, div("r1", 0, 2));
        let found = image(V2016, &nested);
        assert!(
            found.contains(&"IMSC1:1.0:8.2.2/ImageProfileRegionDivs".to_string()),
            "{found:?}"
        );
        // IMSC 1.1: divs with an image element.
        let el = |b: u32, e: u32| {
            format!(
                r##"<div region="r1" begin="{b}s" end="{e}s"><metadata><ttm:item name="altText">a</ttm:item></metadata><image src="#a" type="image/png" tts:extent="20px 10px"/></div>"##
            )
        };
        assert_eq!(image(V2020, &(el(0, 2) + &el(1, 3))), divs(V2020));
        assert_eq!(image(V2020, &(el(0, 1) + &el(1, 3))), none);
        // The rule is one of the Image Profile.
        let d = profiled(
            attrs_doc(
                "",
                &region("r1", 0, 100, ""),
                &(div("r1", 0, 2) + &div("r1", 1, 3)),
            ),
            TEXT_1_0,
        );
        assert!(!imsc1_codes(&d, &named(TEXT_1_0), V2016)
            .iter()
            .any(|c| c.contains("RegionDivs")));
    }

    /// Content that ends at the frame where other content begins is not
    /// shown at the same time, also when the two times are reached by
    /// different sums (at 24 frames per second, 00:00:01:07 plus a dur of
    /// 00:00:02:09 is 3.666666666666667 in floating point, a begin of
    /// 00:00:03:16 is 3.6666666666666665).
    #[test]
    fn back_to_back_frames_are_not_shown_together() {
        use St2067_2Edition::{V2016, V2020};
        let fps = r#"ttp:frameRate="24""#;
        let black = r#"tts:backgroundColor="black""#;
        let two = r#"<region xml:id="r1" tts:origin="0% 0%" tts:extent="60% 50%"/><region xml:id="r2" tts:origin="40% 0%" tts:extent="60% 50%"/>"#;
        // q1 to q3 with a background all the time; q0 and q4 with content.
        let five: String = (0..5)
            .map(|i| {
                let bg = if i == 0 || i == 4 { "" } else { black };
                format!(
                    r#"<region xml:id="q{i}" tts:origin="{}% 0%" tts:extent="20% 50%" {bg}/>"#,
                    i * 20
                )
            })
            .collect();
        let late = r#"<p region="r2" begin="00:00:03:16" end="00:00:05:00">y</p>"#;
        // The first p: begin plus dur; in a seq container; in a div whose
        // begin is the offset of its child.
        let firsts = [
            r#"<p region="r1" begin="00:00:01:07" dur="00:00:02:09">x</p>"#.to_string(),
            r#"<div region="r1" timeContainer="seq"><p dur="00:00:01:07">x</p><p dur="00:00:02:09">x</p></div>"#.to_string(),
            r#"<div begin="00:00:01:00"><div begin="00:00:00:07"><p region="r1" dur="00:00:02:09">x</p></div></div>"#.to_string(),
        ];
        for ed in [V2016, V2020] {
            let (text, image) = if ed == V2016 {
                (TEXT_1_0, IMAGE_1_0)
            } else {
                (TEXT_1_1, IMAGE_1_1)
            };
            // Only the rules on the intermediate synchronic documents (the
            // body's offset times beside frames are another rule).
            let codes = |designator: &str, layout: &str, body: &str| {
                let d = profiled(attrs_doc(fps, layout, body), designator);
                imsc1_codes(&d, &named(designator), ed)
                    .into_iter()
                    .filter(|c| !c.ends_with("/MixedTimeExpressions"))
                    .collect::<Vec<_>>()
            };
            for first in &firsts {
                let found = codes(text, two, &format!("{first}{late}"));
                assert_eq!(found, Vec::<String>::new(), "{ed:?} {first}");
                // One frame later the two overlap.
                let found = codes(text, two, &format!("{first}{}", late.replace(":16", ":15")));
                assert!(
                    found
                        .iter()
                        .any(|c| c.ends_with("/PresentedRegionsOverlap")),
                    "{ed:?} {first}: {found:?}"
                );
            }
            // Four regions presented, the fifth from the end of the first p.
            let shown = r#"<div region="q0" begin="00:00:01:07" dur="00:00:02:09"><p>x</p></div><p region="q4" begin="00:00:03:16" end="00:00:05:00">y</p>"#;
            assert_eq!(codes(text, &five, shown), Vec::<String>::new(), "{ed:?}");
            // Image Profile: one image div after the other in one region.
            let div = |timing: &str| {
                format!(
                    r##"<div region="r1" {timing} smpte:backgroundImage="#i"><metadata><ittm:altText>a</ittm:altText></metadata></div>"##
                )
            };
            let body = div(r#"begin="00:00:01:07" dur="00:00:02:09""#)
                + &div(r#"begin="00:00:03:16" end="00:00:05:00""#);
            let layout = r#"<region xml:id="r1" tts:origin="0px 0px" tts:extent="20px 10px"/>"#;
            let d = profiled(
                attrs_doc(&format!(r#"{fps} tts:extent="640px 480px""#), layout, &body),
                image,
            );
            let found = imsc1_codes(&d, &named(image), ed);
            assert!(
                !found.iter().any(|c| c.ends_with("/ImageProfileRegionDivs")),
                "{ed:?} {found:?}"
            );
        }
    }

    /// Progressive decodability: a document that includes no p has no
    /// first p, so it does not count as the earlier document B.
    #[test]
    fn documents_without_a_p_do_not_set_the_order() {
        use St2067_2Edition::{V2016, V2020};
        let pd = r#"ittp:progressivelyDecodable="true""#;
        for (ed, designator) in [(V2016, TEXT_1_0), (V2020, TEXT_1_1)] {
            // Whether a p is reported as shown after a later one.
            let out_of_order = |layout: &str, body: &str| {
                let d = profiled(attrs_doc(pd, layout, body), designator);
                check_timed_text_document(
                    d.as_bytes(),
                    &named(designator),
                    Path::new("/tt.mxf"),
                    ed,
                )
                .iter()
                .any(|i| format!("{i:?}").contains("further on in the document"))
            };
            let r1 = r#"<region xml:id="r1" tts:extent="100% 50%"/>"#;
            let first = r#"<p region="r1" begin="2s" end="3s">x</p>"#;
            // Shown, the second p does come first.
            let shown = format!(r#"{first}<p region="r1" begin="0s" end="1s">y</p>"#);
            assert!(out_of_order(r1, &shown), "{ed:?}");
            // The second p is active first but empty.
            let empty = format!(r#"{first}<p region="r1" begin="0s" end="1s"></p>"#);
            assert!(!out_of_order(r1, &empty), "{ed:?}");
            // The second p is active first, but its region only later.
            let r2 =
                r#"<region xml:id="r2" tts:origin="0% 50%" tts:extent="100% 50%" begin="5s"/>"#;
            let unshown = format!(r#"{first}<p region="r2" begin="0s" end="1s">y</p>"#);
            assert!(!out_of_order(&format!("{r1}{r2}"), &unshown), "{ed:?}");
        }
    }

    /// Many regions and many paragraphs: the work stays bounded, and past
    /// the regions kept nothing is reported.
    #[test]
    fn intermediate_synchronic_documents_stay_bounded() {
        use St2067_2Edition::V2016;
        let regions = |n: usize| -> String {
            (0..n)
                .map(|i| format!(r#"<region xml:id="r{i}" tts:extent="50% 50%" tts:backgroundColor="black"/>"#))
                .collect()
        };
        let body: String = (0..2000)
            .map(|i| {
                format!(
                    r#"<p region="r{}" begin="{i}s" end="{}s">x</p>"#,
                    i % 1000,
                    i + 2
                )
            })
            .collect();
        let isd = |c: &String| c.contains("PresentedRegions") || c.contains("NotProgressively");
        let d = profiled(
            attrs_doc(
                r#"ittp:progressivelyDecodable="true""#,
                &regions(1000),
                &body,
            ),
            TEXT_1_0,
        );
        let found: Vec<String> = imsc1_codes(&d, &named(TEXT_1_0), V2016)
            .into_iter()
            .filter(isd)
            .collect();
        assert_eq!(
            found,
            [
                "IMSC1:1.0:6.8.2/PresentedRegionsOverlap",
                "IMSC1:1.0:6.8.3/TooManyPresentedRegions"
            ]
        );
        let d = profiled(attrs_doc("", &regions(1025), &body), TEXT_1_0);
        assert!(!imsc1_codes(&d, &named(TEXT_1_0), V2016).iter().any(isd));
    }

    /// The Hypothetical Render Model over text (IMSC 1.0 §6.10 and §9, 1.1
    /// §7.10 and §10): the glyph buffer, painting in time from the first
    /// document on, and painting from scratch from a later one.
    #[test]
    fn hypothetical_render_model_of_text() {
        use St2067_2Edition::{V2016, V2020};
        let hrm = |ed: St2067_2Edition, layout: &str, body: &str| -> Vec<String> {
            let designator = if ed == V2016 { TEXT_1_0 } else { TEXT_1_1 };
            let d = profiled(attrs_doc("", layout, body), designator);
            imsc1_codes(&d, &named(designator), ed)
                .into_iter()
                .filter(|c| c.contains("RenderModel"))
                .collect()
        };
        // 40 different characters.
        let forty = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmn";
        // Spans that each specify a background colour: each paints the
        // root container (the default region) once more.
        let bg = |n: usize| -> String {
            (0..n)
                .map(|_| r#"<span tts:backgroundColor="black">a</span>"#)
                .collect()
        };
        for ed in [V2016, V2020] {
            let (exceeded, later) = match ed {
                V2016 => (
                    "IMSC1:1.0:6.10/RenderModelExceeded",
                    "IMSC1:1.0:6.10/RenderModelLaterStart",
                ),
                _ => (
                    "IMSC1:1.1:7.10/RenderModelExceeded",
                    "IMSC1:1.1:7.10/RenderModelLaterStart",
                ),
            };
            let none: Vec<String> = Vec::new();
            // A subtitle of 40 glyphs of 1c: 40 × (1/15)² of the buffer.
            let p = |fs: &str, text: &str| {
                format!(r#"<div><p begin="0s" end="2s" tts:fontSize="{fs}">{text}</p></div>"#)
            };
            assert_eq!(hrm(ed, "", &p("100%", forty)), none, "{ed:?}");
            // At three times the size (a fifth of the root container
            // height): 40 × 0.04 = 1.6 of the buffer, and 1.33s to render.
            assert_eq!(hrm(ed, "", &p("300%", forty)), [exceeded], "{ed:?}");
            // One glyph drawn many times counts once; white space is left
            // out.
            let many = "A A ".repeat(500);
            assert_eq!(hrm(ed, "", &p("300%", &many)), none, "{ed:?}");
            // The same letters at two sizes are different glyphs.
            let two = format!(
                r#"<div><p begin="0s" end="2s" tts:fontSize="250%">{}<span tts:fontSize="110%">{}</span></p></div>"#,
                &forty[..20],
                &forty[..20]
            );
            assert_eq!(hrm(ed, "", &two), [exceeded], "{ed:?}");

            // A second subtitle 50ms after the first: clearing alone takes
            // 1/12s.
            let seq = |b2: &str, t1: &str, t2: &str| {
                format!(
                    r#"<div><p begin="0s" end="1s">{t1}</p><p begin="{b2}" end="3s">{t2}</p></div>"#
                )
            };
            assert_eq!(hrm(ed, "", &seq("1s", "abc", "xyz")), none, "{ed:?}");
            // Taking a line away 50ms after adding one clears and paints
            // again too.
            let close =
                r#"<div><p begin="0s" end="1.05s">abc</p><p begin="1s" end="3s">xyz</p></div>"#;
            assert_eq!(hrm(ed, "", close), [exceeded], "{ed:?}");
            let close = r#"<div><p begin="0s" end="3s">abc</p><p begin="1s" end="3s">xyz</p><p begin="1.05s" end="3s">uvw</p></div>"#;
            assert_eq!(hrm(ed, "", close), [exceeded], "{ed:?}");
            // The same glyphs again 50ms later: taken as one document.
            let same = r#"<div><p begin="0s" end="1s">abc</p><p begin="1s" end="1.05s">abc</p><p begin="1.05s" end="3s">abc</p></div>"#;
            assert_eq!(hrm(ed, "", same), none, "{ed:?}");
            // An empty document of 20ms between two subtitles is left out.
            assert_eq!(hrm(ed, "", &seq("1.02s", "abc", "xyz")), none, "{ed:?}");

            // 13 backgrounds on the root container: 13/12s, too long for
            // the first document at 0s, but not after an empty one when it
            // starts at 5s.
            let first = |b: &str| format!(r#"<div><p begin="{b}" end="9s">{}</p></div>"#, bg(13));
            assert_eq!(hrm(ed, "", &first("0s")), [exceeded], "{ed:?}");
            assert_eq!(hrm(ed, "", &first("5s")), none, "{ed:?}");
            // A second subtitle that brings the backgrounds to 12: in time
            // after the first, but more than 1s from scratch. (Had it the
            // same glyphs, it would be taken with the first.)
            let grow = format!(
                r#"<div><p begin="0s" end="9s">{}</p><p begin="5s" end="9s">{}</p></div>"#,
                bg(7),
                bg(5).replace(">a<", ">b<")
            );
            assert_eq!(hrm(ed, "", &grow), [later], "{ed:?}");
            // A region with a background colour, half the root container,
            // presented all the time, counts for half of it.
            let region =
                r#"<region xml:id="r1" tts:extent="100% 50%" tts:backgroundColor="black"/>"#;
            let grow_in = format!(
                r#"<div region="r1"><p begin="0s" end="9s">{}</p><p begin="5s" end="9s">{}</p></div>"#,
                bg(10),
                bg(13).replace(">a<", ">b<")
            );
            assert_eq!(hrm(ed, region, &grow_in), [later], "{ed:?}");

            // Not run when a set element may change the styles.
            let set = format!(
                r#"<div><p begin="0s" end="2s" tts:fontSize="300%"><set begin="1s" tts:fontSize="100%"/>{forty}</p></div>"#
            );
            assert_eq!(hrm(ed, "", &set), none, "{ed:?}");
            // Nor when text is in no region of a document that has some.
            let r = r#"<region xml:id="r1"/>"#;
            assert_eq!(hrm(ed, r, &p("300%", forty)), none, "{ed:?}");
            // In px without tts:extent on tt the glyph area is not known,
            // and counts as 0.
            assert_eq!(hrm(ed, "", &p("200px", forty)), none, "{ed:?}");
        }
        // CJK Unified Ideographs render at half the rate (Ren 0.6): 40 of
        // them at 2c take 40 × (2/15)² / 0.6 = 1.19s.
        let cjk: String = ('\u{4e00}'..).take(40).collect();
        let d = format!(r#"<div><p begin="0s" end="2s" tts:fontSize="200%">{cjk}</p></div>"#);
        assert_eq!(hrm(V2020, "", &d), ["IMSC1:1.1:7.10/RenderModelExceeded"]);
        let latin = format!(r#"<div><p begin="0s" end="2s" tts:fontSize="200%">{forty}</p></div>"#);
        assert_eq!(hrm(V2020, "", &latin), Vec::<String>::new());
    }

    /// The Hypothetical Render Model over images (IMSC 1.0 §9.4, 1.1
    /// §10.4): decoding takes the pixels of the image over 2^20 per
    /// second, copying an image of the document before its area over 6.
    #[test]
    fn hypothetical_render_model_of_images() {
        use St2067_2Edition::{V2016, V2020};
        for ed in [V2016, V2020] {
            let (designator, code) = match ed {
                V2016 => (IMAGE_1_0, "IMSC1:1.0:6.10/RenderModelExceeded"),
                _ => (IMAGE_1_1, "IMSC1:1.1:7.10/RenderModelExceeded"),
            };
            let div = |src: &str, b: &str, e: &str| {
                format!(
                    r#"<div region="r1" begin="{b}" end="{e}" smpte:backgroundImage="{src}"><metadata><ittm:altText>x</ittm:altText></metadata></div>"#
                )
            };
            let doc = |body: &str| {
                profiled(
                    attrs_doc(
                        r#"tts:extent="1920px 1080px""#,
                        r#"<region xml:id="r1" tts:extent="1920px 1080px"/>"#,
                        body,
                    ),
                    designator,
                )
            };
            let run = |body: &str, sizes: &[(&str, (u32, u32))]| -> Vec<String> {
                let sizes: HashMap<String, (u32, u32)> = sizes
                    .iter()
                    .map(|(uri, s)| (type5(&NAMESPACE_URL, uri), *s))
                    .collect();
                check_timed_text_document_with_images(
                    doc(body).as_bytes(),
                    &named(designator),
                    Path::new("/tt.mxf"),
                    ed,
                    &sizes,
                )
                .into_iter()
                .map(|i| i.code)
                .filter(|c| c.contains("RenderModel"))
                .collect()
            };
            let full = (1920, 1080);
            let one = div("a.png", "0s", "2s");
            // A full frame image takes 1.98s to decode.
            assert_eq!(run(&one, &[("a.png", full)]), [code], "{ed:?}");
            assert_eq!(run(&one, &[("a.png", (1920, 200))]), Vec::<String>::new());
            // An image wider than its region counts at the region's width:
            // 8000 by 200 pixels would take 1.53s, 1920 by 200 0.37s.
            assert_eq!(run(&one, &[("a.png", (8000, 200))]), Vec::<String>::new());
            // An image whose size is not known counts as taking no time.
            assert_eq!(run(&one, &[]), Vec::<String>::new(), "{ed:?}");
            // The same image again 0.2s later is taken as the same
            // document; another image of 0.29s to decode 0.5s later is
            // decoded in time, 0.2s later not.
            let small = (1000, 300);
            let two = |src: &str, b: &str| div("a.png", "0s", b) + &div(src, b, "4s");
            assert_eq!(
                run(&two("a.png", "0.2s"), &[("a.png", small)]),
                Vec::<String>::new()
            );
            assert_eq!(
                run(&two("b.png", "0.5s"), &[("a.png", small), ("b.png", small)]),
                Vec::<String>::new()
            );
            assert_eq!(
                run(&two("b.png", "0.2s"), &[("a.png", small), ("b.png", small)]),
                [code],
                "{ed:?}"
            );
        }
    }

    /// Many paragraphs and characters: the Hypothetical Render Model stays
    /// bounded.
    #[test]
    fn hypothetical_render_model_stays_bounded() {
        use St2067_2Edition::V2016;
        let body: String = (0..20000)
            .map(|i| {
                format!(
                    r#"<p begin="{}s" end="{}s">{}</p>"#,
                    f64::from(i) * 0.04,
                    f64::from(i) * 0.04 + 600.0,
                    "abcdefghij"
                )
            })
            .collect();
        let d = profiled(attrs_doc("", "", &format!("<div>{body}</div>")), TEXT_1_0)
            .replace(r#"end="10s""#, "");
        let start = std::time::Instant::now();
        let _ = imsc1_codes(&d, &named(TEXT_1_0), V2016);
        assert!(start.elapsed().as_secs() < 60);
    }

    /// IMSC 1.0 §6.9: ttp:profile on tt, unless the document claims
    /// EBU-TT-D or SDP-US, and never both profiles in the elements.
    #[test]
    fn profile_signalling_under_imsc_1_0() {
        use St2067_2Edition::V2016;
        let ebu = "urn:ebu:tt:distribution:2014-01";
        let head = |meta: &str| {
            attrs_doc("", "", r#"<div><p tts:lineHeight="125%">x</p></div>"#)
                .replace("</metadata>", &format!("{meta}</metadata>"))
        };
        let conforms =
            |v: &str| format!("<ebuttm:conformsToStandard>{v}</ebuttm:conformsToStandard>");
        let cases: Vec<(String, &str, &[&str])> = vec![
            // No ttp:profile at all.
            (head(""), TEXT_1_0, &["IMSC1:1.0:6.9/ProfileSignalling"]),
            // A ttp:profile element beside the attribute.
            (
                profiled(
                    head(r#"<ttp:profile use="http://www.w3.org/ns/ttml/profile/imsc1/text"/>"#),
                    TEXT_1_0,
                ),
                TEXT_1_0,
                &["IMSC1:1.0:6.9/ProfileSignalling"],
            ),
            // EBU-TT-D: both URIs in ebuttm:conformsToStandard, no
            // ttp:profile.
            (head(&(conforms(ebu) + &conforms(TEXT_1_0))), TEXT_1_0, &[]),
            (
                head(&conforms(ebu)),
                TEXT_1_0,
                &["IMSC1:1.0:6.9/ProfileSignalling"],
            ),
            (
                profiled(head(&(conforms(ebu) + &conforms(TEXT_1_0))), TEXT_1_0),
                TEXT_1_0,
                &["IMSC1:1.0:6.9/ProfileSignalling"],
            ),
            // SDP-US: the ttp:profile element, no attribute.
            (
                head(r#"<ttp:profile use="http://www.w3.org/ns/ttml/profile/sdp-us"/>"#),
                TEXT_1_0,
                &[],
            ),
            // Both profiles claimed by the elements, whatever the
            // descriptor says; the image claim also disagrees with it.
            (
                head(&(conforms(ebu) + &conforms(TEXT_1_0) + &conforms(IMAGE_1_0))),
                TEXT_1_0,
                &[
                    "IMSC1:1.0:6.9/ProfileSignalBothProfiles",
                    "IMSC1:1.0:6.9/ProfileSignalling",
                ],
            ),
            // No IMSC designator in the descriptor: only the elements.
            (head(""), "http://example.com/superset", &[]),
        ];
        for (d, designator, expected) in cases {
            assert_eq!(imsc1_codes(&d, &named(designator), V2016), expected, "{d}");
        }
    }

    /// The message of the Image Profile feature rule names the features;
    /// a long list is cut to the first and a count.
    #[test]
    fn image_profile_features_are_named() {
        let message = |body: &str| {
            let d = profiled(attrs_doc("", "", body), IMAGE_1_0);
            check_timed_text_document(
                d.as_bytes(),
                &named(IMAGE_1_0),
                Path::new("/tt.mxf"),
                St2067_2Edition::V2016,
            )
            .into_iter()
            .find(|i| i.code == "IMSC1:1.0:8.4/ImageProfileProhibitedFeature")
            .map(|i| (i.message, i.detail.unwrap_or_default()))
            .unwrap_or_default()
        };
        let (m, detail) = message(r#"<div tts:textAlign="center"/>"#);
        assert_eq!(m, "The timed text document uses #textAlign, #textAlign-absolute and #textAlign-relative, which the IMSC 1.0 Image Profile does not allow.");
        assert!(
            detail.contains(
                r#"tts:textAlign="center" (#textAlign, #textAlign-absolute, #textAlign-relative)"#
            ),
            "{detail}"
        );
        let (m, _) = message(
            r#"<div tts:fontFamily="Arial,serif" tts:padding="1px 2px" tts:wrapOption="noWrap" tts:lineHeight="1em"/>"#,
        );
        assert_eq!(m, "The timed text document uses #fontFamily and 7 more features, which the IMSC 1.0 Image Profile does not allow.");
    }

    /// Progressive decodability: timing in head counts only when the
    /// document says it is progressively decodable, on tt.
    #[test]
    fn progressive_decodability_reads_head_timing_and_references() {
        use St2067_2Edition::V2016;
        let d =
            |tt: &str, layout: &str, body: &str| profiled(attrs_doc(tt, layout, body), TEXT_1_0);
        let pd = r#"ittp:progressivelyDecodable=" true ""#;
        let x = named(TEXT_1_0);
        let code = ["IMSC1:1.0:6.7.2/NotProgressivelyDecodable"];
        let region = r#"<region xml:id="r1" tts:extent="80% 10%" begin="0s"/>"#;
        assert_eq!(
            imsc1_codes(
                &d(pd, region, r#"<div><p region="r1">x</p></div>"#),
                &x,
                V2016
            ),
            code
        );
        assert!(imsc1_codes(
            &d("", region, r#"<div><p region="r1">x</p></div>"#),
            &x,
            V2016
        )
        .is_empty());
        // A reference back, to an ancestor, or to no element at all is fine.
        let back = r#"<div xml:id="d1"><p xml:id="p1">x</p><p style="p1 d1 nowhere">y</p></div>"#;
        assert!(imsc1_codes(&d(pd, "", back), &x, V2016).is_empty());
        // smpte:backgroundImage naming a later smpte:image.
        let later = r##"<div smpte:backgroundImage="#img"><p>x</p></div><div><smpte:image xml:id="img" imagetype="PNG" encoding="Base64">AAAA</smpte:image></div>"##;
        // (A descriptor naming no IMSC profile, as smpte:image is an image.)
        let superset = named("http://example.com/superset");
        assert_eq!(imsc1_codes(&d(pd, "", later), &superset, V2016), code);
    }

    /// Timing: the body of these documents carries no timing.
    #[test]
    fn untimed_content_and_mixed_time_syntax_are_warnings() {
        use St2067_2Edition::{V2016, V2020};
        let doc = |body: &str| {
            profiled(attrs_doc("", "", body), TEXT_1_0).replace(r#" begin="0s" end="10s">"#, ">")
        };
        let found = |d: &str, designator: &str, ed| {
            check_timed_text_document(d.as_bytes(), &named(designator), Path::new("/tt.mxf"), ed)
                .into_iter()
                .filter(|i| i.code.starts_with("IMSC1:"))
                .collect::<Vec<_>>()
        };
        let codes_of = |d: &str, ed| {
            found(d, TEXT_1_0, ed)
                .into_iter()
                .map(|i| (i.code, i.severity))
                .collect::<Vec<_>>()
        };
        let w = crate::diagnostics::Severity::Warning;
        // begin and dur: timed in IMSC 1.1, not in IMSC 1.0 (end asked).
        let dur = doc(r#"<div><p begin="0s" dur="1s">x</p></div>"#);
        assert_eq!(
            codes_of(&dur, V2016),
            [("IMSC1:1.0:6.11/ContentNotTimed".to_string(), w)]
        );
        assert!(codes_of(&dur, V2020).is_empty());
        // begin on the div, end on the p.
        let split = doc(r#"<div begin="0s"><p end="1s">x<span>y</span></p></div>"#);
        assert!(codes_of(&split, V2016).is_empty());
        // No begin anywhere: text, a br and an image count as content,
        // white space does not.
        let untimed = doc(
            r#"<div> <p end="1s">x</p><p end="1s"><br/></p><div end="1s" smpte:backgroundImage="a.png"/></div>"#,
        );
        let timed = found(&untimed, TEXT_1_1, V2020)
            .into_iter()
            .filter(|i| i.code == "IMSC1:1.1:7.12.13/ContentNotTimed")
            .collect::<Vec<_>>();
        assert_eq!(timed.len(), 1);
        let detail = timed[0].detail.as_deref().unwrap_or_default();
        assert_eq!(detail.matches("line 4").count(), 3, "{detail}");
        assert!(detail.contains("<p end=\"1s\">"), "{detail}");
        // Clock and offset times (IMSC 1.0 only).
        let mixed = doc(r#"<div begin="00:00:00:00" end="10s"><p>x</p></div>"#);
        assert_eq!(
            codes_of(&mixed, V2016),
            [("IMSC1:1.0:6.11/MixedTimeExpressions".to_string(), w)]
        );
        assert!(codes_of(&mixed, V2020).is_empty());
    }

    /// A finding names at most five places and how many more there are; a
    /// c unit in tts:origin is reported once, as a c unit.
    #[test]
    fn attribute_findings_are_bounded_and_not_reported_twice() {
        let regions: String = (0..12)
            .map(|i| format!(r#"<region xml:id="r{i}"/>"#))
            .collect();
        let d = attrs_doc("", &regions, r#"<div><p tts:origin="1c 1c">x</p></div>"#);
        let found = check_timed_text_document(
            d.as_bytes(),
            &named(TEXT_1_1),
            Path::new("/tt.mxf"),
            St2067_2Edition::V2020,
        );
        let codes: Vec<&str> = found.iter().map(|i| i.code.as_str()).collect();
        assert_eq!(
            codes,
            [
                "IMSC1:1.1:7.12.8/CellUnitsOutsideLinePadding",
                "IMSC1:1.1:8.4.2/RegionExtent"
            ]
        );
        let detail = found[1].detail.as_deref().unwrap_or_default();
        assert_eq!(detail.matches("has no tts:extent").count(), 5, "{detail}");
        assert!(detail.ends_with("(and 7 more; 12 in all)"), "{detail}");
        assert!(detail.contains("line 3, column "), "{detail}");
    }

    /// Under the IMSC 1.1 Text Profile a tts:extent that reaches a region
    /// only through a referenced or nested style is a warning
    /// (RegionExtentFromStyle); none by any way, or auto, stays an error.
    /// IMSC 1.0 keeps the text as written.
    #[test]
    fn region_extent_through_styles() {
        use St2067_2Edition::{V2016, V2020};
        let d = |styling: &str, layout: &str| {
            attrs_doc("", layout, r#"<div region="r1"><p>x</p></div>"#)
                .replace("<layout>", &format!("<styling>{styling}</styling><layout>"))
        };
        let w = crate::diagnostics::Severity::Warning;
        let e = crate::diagnostics::Severity::Error;
        let of = |d: &str,
                  designator: &str,
                  ed: St2067_2Edition|
         -> Vec<(String, crate::diagnostics::Severity)> {
            check_timed_text_document(d.as_bytes(), &named(designator), Path::new("/tt.mxf"), ed)
                .into_iter()
                .filter(|i| i.code.contains("RegionExtent"))
                .map(|i| (i.code, i.severity))
                .collect()
        };
        let referenced = d(
            r#"<style xml:id="s0" tts:extent="80% 10%"/><style xml:id="s1" style="s0"/>"#,
            r#"<region xml:id="r1" style="s1"/>"#,
        );
        let nested = d(
            "",
            r#"<region xml:id="r1"><style tts:extent="80rw 10rh"/></region>"#,
        );
        for doc in [&referenced, &nested] {
            assert_eq!(
                of(doc, TEXT_1_1, V2020),
                [("IMSC1:1.1:8.4.2/RegionExtentFromStyle".to_string(), w)]
            );
        }
        assert_eq!(
            of(&referenced, TEXT_1_0, V2016),
            [("IMSC1:1.0:7.4/RegionExtent".to_string(), e)]
        );
        // auto through a style, a style without an extent, and a nested
        // style overriding a referenced extent with auto.
        for (styling, layout) in [
            (
                r#"<style xml:id="s1" tts:extent="auto"/>"#,
                r#"<region xml:id="r1" style="s1"/>"#,
            ),
            (
                r#"<style xml:id="s1" tts:origin="0% 0%"/>"#,
                r#"<region xml:id="r1" style="s1"/>"#,
            ),
            (
                r#"<style xml:id="s1" tts:extent="80% 10%"/>"#,
                r#"<region xml:id="r1" style="s1"><style tts:extent="auto"/></region>"#,
            ),
        ] {
            assert_eq!(
                of(&d(styling, layout), TEXT_1_1, V2020),
                [("IMSC1:1.1:8.4.2/RegionExtent".to_string(), e)],
                "{layout}"
            );
        }
        // The region's own attribute wins and is checked as before.
        let own = d(
            r#"<style xml:id="s1" tts:extent="80% 10%"/>"#,
            r#"<region xml:id="r1" style="s1" tts:extent="auto"/>"#,
        );
        assert_eq!(
            of(&own, TEXT_1_1, V2020),
            [("IMSC1:1.1:8.4.2/RegionExtent".to_string(), e)]
        );
        // Layout before styling: the styles named are read before the
        // region is judged.
        let late = d(
            "",
            r#"<region xml:id="r1" style="s1"/>"#,
        )
        .replace("<styling></styling>", "")
        .replace(
            "</layout>",
            r#"</layout><styling><style xml:id="s1" style="s0"/><style xml:id="s0" tts:extent="80% 10%"/></styling>"#,
        );
        assert_eq!(
            of(&late, TEXT_1_1, V2020),
            [("IMSC1:1.1:8.4.2/RegionExtentFromStyle".to_string(), w)]
        );
        // Not known, so not judged: a loop of references (with an extent),
        // a chain past MAX_CHAIN, more nested styles than are read.
        let looped = d(
            r#"<style xml:id="s1" style="s2" tts:extent="80% 10%"/><style xml:id="s2" style="s1"/>"#,
            r#"<region xml:id="r1" style="s1"/>"#,
        );
        let n = crate::mxf::ttml_style::MAX_CHAIN + 5;
        let chain: String = (0..n)
            .map(|i| match i {
                0 => r#"<style xml:id="s0" tts:extent="80% 10%"/>"#.to_string(),
                i => format!(r#"<style xml:id="s{i}" style="s{}"/>"#, i - 1),
            })
            .collect();
        let long = d(
            &chain,
            &format!(r#"<region xml:id="r1" style="s{}"/>"#, n - 1),
        );
        let many = d(
            "",
            &format!(
                r#"<region xml:id="r1">{}<style tts:extent="80% 10%"/></region>"#,
                "<style/>".repeat(64)
            ),
        );
        for doc in [&looped, &long, &many] {
            assert_eq!(of(doc, TEXT_1_1, V2020), [], "{doc}");
        }
        // From an initial element alone: the warning too (contested); auto
        // from one stays an error.
        for (value, want) in [
            ("80% 10%", ("IMSC1:1.1:8.4.2/RegionExtentFromStyle", w)),
            ("auto", ("IMSC1:1.1:8.4.2/RegionExtent", e)),
        ] {
            let doc = d(
                &format!(r#"<initial tts:extent="{value}"/>"#),
                r#"<region xml:id="r1"/>"#,
            );
            assert_eq!(
                of(&doc, TEXT_1_1, V2020),
                [(want.0.to_string(), want.1)],
                "{value}"
            );
        }
        // The Image Profile keeps its own rule.
        let image = d(
            r#"<style xml:id="s1" tts:extent="80px 10px"/>"#,
            r#"<region xml:id="r1" style="s1"/>"#,
        );
        assert_eq!(
            of(&image, IMAGE_1_1, V2020),
            [("IMSC1:1.1:9.4.2/ImageProfileRegionExtent".to_string(), e)]
        );
    }
}
