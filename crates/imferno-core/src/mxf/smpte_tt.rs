//! The SMPTE-TT checks of a timed text document (ST 2052-1:2010, cited by
//! ST 2067-2:2013 §5.4.2): the extension vocabulary of §5.5 and §5.7
//! (smpte:data, smpte:image, smpte:information, smpte:backgroundImage and
//! its position attributes) and the profile designator of §5.8. The TTML
//! 1.0 validity of the document is [`crate::mxf::ttml_valid`]'s.
//!
//! [`Scan`] is fed the elements and text of the document as the XML reader
//! meets them, as [`crate::mxf::ttml_valid::Validity`] is. Memory is
//! bounded: a small frame per open element (the reader already keeps one),
//! at most [`MAX_IDS`] xml:id values and [`MAX_REFS`] references, at most
//! [`MAX_PLACES`] places per rule, and a fixed state for the Base64 text
//! of the element being read. Each value and each character of text is
//! read once.

use std::collections::{BTreeMap, HashMap};

use crate::catalogue::st2052_1::{self, St2052_1Edition};
use crate::diagnostics::rule::Rule;
use crate::mxf::ttml_imsc::{clip, Finding, Places, TTP_NS, TT_NS, XML_NS};
use crate::mxf::ttml_valid::{VAttr, VElement};

/// The SMPTE-TT namespace (§5.3, Table 3).
pub(crate) const SMPTE_TT_NS: &str = "http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt";
/// The designator of the SMPTE-TT profile (§5.8).
pub(crate) const DESIGNATOR: &str =
    "http://www.smpte-ra.org/schemas/2052-1/2010/profiles/smpte-tt-full";

/// Most xml:id values kept; past it no fragment is reported.
pub const MAX_IDS: usize = 65_536;
/// Most fragment references kept for resolving at the end.
pub const MAX_REFS: usize = 65_536;

/// The PNG signature (ISO/IEC 15948 §5.2).
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// What each finding is about; one per rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Data,
    Image,
    Information,
    Encoded,
    InformationValue,
    BackgroundValue,
    BackgroundReference,
    BackgroundExtension,
    Profile,
}

impl Kind {
    fn rule(self) -> &'static Rule<St2052_1Edition> {
        match self {
            Kind::Data => &st2052_1::DataPlacement,
            Kind::Image => &st2052_1::ImagePlacement,
            Kind::Information => &st2052_1::InformationPlacement,
            Kind::Encoded => &st2052_1::EncodedContentInvalid,
            Kind::InformationValue => &st2052_1::InformationValueInvalid,
            Kind::BackgroundValue => &st2052_1::BackgroundImageValueInvalid,
            Kind::BackgroundReference => &st2052_1::BackgroundImageReference,
            Kind::BackgroundExtension => &st2052_1::BackgroundImageExtension,
            Kind::Profile => &st2052_1::ProfileDesignator,
        }
    }

    fn message(self) -> &'static str {
        match self {
            Kind::Data => {
                "The timed text document has more than one smpte:data element, or one outside head and outside any TTML metadata element."
            }
            Kind::Image => {
                "smpte:image elements of the timed text document are not children of a TTML metadata element."
            }
            Kind::Information => {
                "The timed text document has more than one smpte:information element, or one outside head."
            }
            Kind::Encoded => {
                "smpte:data or smpte:image elements of the timed text document do not hold Base64 text of the encoding and image type SMPTE-TT defines."
            }
            Kind::InformationValue => {
                "Attributes of smpte:information in the timed text document have values SMPTE-TT does not give them."
            }
            Kind::BackgroundValue => {
                "smpte:backgroundImage attributes of the timed text document have values SMPTE-TT does not give them."
            }
            Kind::BackgroundReference => {
                "smpte:backgroundImage fragments in the timed text document name no smpte:image element of the document."
            }
            Kind::BackgroundExtension => {
                "Background images the timed text document references have URIs without the .png extension of their image type."
            }
            Kind::Profile => {
                "The timed text document does not reference the SMPTE-TT profile designator."
            }
        }
    }
}

/// What is kept of each open element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Node {
    Head,
    /// A metadata element of the TT namespace; `true` when its parent is
    /// head.
    Metadata(bool),
    Data,
    Image,
    Information,
    Other,
}

/// The Base64 text of a smpte:data or smpte:image element, read as it
/// comes (RFC 4648 §4), white space left out.
#[derive(Debug, Default)]
struct Base64 {
    /// Characters of the alphabet and padding read.
    n: u64,
    pad: u8,
    /// The first thing wrong, if any.
    bad: Option<String>,
    /// The first bytes decoded, up to eight.
    head: Vec<u8>,
    /// Sextets not yet decoded into bytes.
    bits: u32,
    nbits: u8,
}

impl Base64 {
    fn push(&mut self, c: char) {
        if self.bad.is_some() || matches!(c, ' ' | '\t' | '\n' | '\r') {
            return;
        }
        self.n += 1;
        if c == '=' {
            self.pad += 1;
            if self.pad > 2 {
                self.bad = Some("more than two padding characters".into());
            }
            return;
        }
        let v = match c {
            'A'..='Z' => c as u32 - 'A' as u32,
            'a'..='z' => c as u32 - 'a' as u32 + 26,
            '0'..='9' => c as u32 - '0' as u32 + 52,
            '+' => 62,
            '/' => 63,
            _ => {
                self.bad = Some(format!(
                    "the character {} is not of the Base64 alphabet",
                    shown(c)
                ));
                return;
            }
        };
        if self.pad > 0 {
            self.bad = Some("Base64 text after the padding".into());
            return;
        }
        if self.head.len() < PNG_SIGNATURE.len() {
            self.bits = (self.bits << 6) | v;
            self.nbits += 6;
            if self.nbits >= 8 {
                self.nbits -= 8;
                self.head.push((self.bits >> self.nbits) as u8);
                self.bits &= (1 << self.nbits) - 1;
            }
        }
    }

    /// What is wrong with the text read, if anything.
    fn problem(&self) -> Option<String> {
        if let Some(b) = &self.bad {
            return Some(b.clone());
        }
        (!self.n.is_multiple_of(4))
            .then(|| format!("{} Base64 characters, not a multiple of four", self.n))
    }
}

/// A character as a finding shows it.
fn shown(c: char) -> String {
    if c.is_control() {
        format!("U+{:04X}", c as u32)
    } else {
        format!("'{c}'")
    }
}

/// The smpte:data or smpte:image element being read.
#[derive(Debug)]
struct Encoded {
    /// The depth of the element in the stack (its frame is the last when
    /// its own text is read).
    depth: usize,
    at: usize,
    label: String,
    /// The text is read only when the encoding is Base64.
    base64: Option<Base64>,
    /// smpte:image of imagetype PNG.
    png: bool,
    child: bool,
}

/// The SMPTE-TT checks over one document (see the module documentation).
#[derive(Debug, Default)]
pub struct Scan {
    found: BTreeMap<Kind, Places>,
    stack: Vec<Node>,
    data: usize,
    information: usize,
    /// xml:id → the qualified name of its element and whether it is
    /// smpte:image.
    ids: HashMap<String, (String, bool)>,
    ids_full: bool,
    /// Fragments of smpte:backgroundImage: where, the id.
    refs: Vec<(usize, String)>,
    refs_full: bool,
    /// The document element, where it starts, when it is tt.
    tt: Option<usize>,
    profile: bool,
    encoded: Option<Encoded>,
}

impl Scan {
    pub fn new() -> Self {
        Self::default()
    }

    fn add(&mut self, kind: Kind, at: usize, what: impl FnOnce() -> String) {
        self.found.entry(kind).or_default().add(at, what);
    }

    /// An element starts at byte offset `at`; `empty` when it has no
    /// content (`<x/>`).
    pub fn start(&mut self, at: usize, e: &VElement, attrs: &[VAttr], empty: bool) {
        let root = self.stack.is_empty();
        let ns = e.ns.unwrap_or_default();
        let value = |ns: &str, local: &str| {
            attrs
                .iter()
                .find(|a| a.ns == Some(ns) && a.local == local)
                .and_then(|a| a.value)
                .map(|v| v.trim_matches(lwsp))
        };
        let id = value(XML_NS, "id");
        // Formatted only for a place that is shown.
        let label = || match id {
            Some(id) => format!("<{} xml:id=\"{}\">", clip(e.qname), clip(id)),
            None => format!("<{}>", clip(e.qname)),
        };
        // An element inside smpte:data or smpte:image.
        if let Some(enc) = self.encoded.as_mut() {
            if enc.depth == self.stack.len() && !enc.child {
                enc.child = true;
                let (l, c) = (enc.label.clone(), clip(e.qname));
                self.add(Kind::Encoded, at, || format!("{l} holds the element <{c}>"));
            }
        }
        let node = match (ns, e.local) {
            (TT_NS, "head") => Node::Head,
            (TT_NS, "metadata") => Node::Metadata(self.stack.last() == Some(&Node::Head)),
            (SMPTE_TT_NS, "data") => Node::Data,
            (SMPTE_TT_NS, "image") => Node::Image,
            (SMPTE_TT_NS, "information") => Node::Information,
            _ => Node::Other,
        };
        if root && ns == TT_NS && e.local == "tt" {
            self.tt = Some(at);
            if value(TTP_NS, "profile") == Some(DESIGNATOR) {
                self.profile = true;
            }
        }
        if ns == TTP_NS && e.local == "profile" && value("", "use") == Some(DESIGNATOR) {
            self.profile = true;
        }
        if let Some(id) = id {
            if !self.ids.contains_key(id) {
                if self.ids.len() >= MAX_IDS {
                    self.ids_full = true;
                } else {
                    self.ids
                        .insert(id.to_string(), (clip(e.qname), node == Node::Image));
                }
            }
        }
        let parent = self.stack.last().copied();
        match node {
            Node::Data => {
                self.data += 1;
                if self.data > 1 {
                    self.add(Kind::Data, at, || {
                        format!("{}: a second smpte:data element", label())
                    });
                } else if !matches!(parent, Some(Node::Head | Node::Metadata(_))) {
                    self.add(Kind::Data, at, || {
                        format!(
                            "{}: not a child of head or of a TTML metadata element",
                            label()
                        )
                    });
                }
            }
            Node::Image if !matches!(parent, Some(Node::Metadata(_))) => {
                self.add(Kind::Image, at, || {
                    format!("{}: not a child of a TTML metadata element", label())
                });
            }
            Node::Information => {
                self.information += 1;
                if self.information > 1 {
                    self.add(Kind::Information, at, || {
                        format!("{}: a second smpte:information element", label())
                    });
                } else if !matches!(parent, Some(Node::Head | Node::Metadata(true))) {
                    self.add(Kind::Information, at, || {
                        format!("{}: not in head", label())
                    });
                }
                self.information_values(at, &label, attrs);
            }
            _ => {}
        }
        if matches!(node, Node::Data | Node::Image) && self.encoded.is_none() {
            let mut problems: Vec<String> = Vec::new();
            let encoding = value("", "encoding");
            let base64 = encoding.is_some_and(|v| v.eq_ignore_ascii_case("Base64"));
            if let Some(v) = encoding.filter(|_| !base64) {
                problems.push(format!("encoding=\"{}\": not Base64", clip(v)));
            }
            let mut png = false;
            if node == Node::Image {
                match value("", "imagetype") {
                    Some("PNG") => png = true,
                    Some(v) => problems.push(format!("imagetype=\"{}\": not PNG", clip(v))),
                    None => {}
                }
            }
            for p in problems {
                self.add(Kind::Encoded, at, || format!("{} {p}", label()));
            }
            self.encoded = Some(Encoded {
                depth: self.stack.len() + 1,
                at,
                label: label(),
                base64: base64.then(Base64::default),
                png,
                child: false,
            });
        }
        for a in attrs.iter().filter(|a| a.ns == Some(SMPTE_TT_NS)) {
            let Some(raw) = a.value else { continue };
            self.background(at, &label, a.qname, a.local, raw);
        }
        self.stack.push(node);
        if empty {
            self.end();
        }
    }

    /// The attributes of smpte:information (§5.7.4).
    fn information_values(&mut self, at: usize, label: &dyn Fn() -> String, attrs: &[VAttr]) {
        for a in attrs.iter().filter(|a| a.ns == Some("")) {
            let Some(raw) = a.value else { continue };
            let v = raw.trim_matches(lwsp);
            let problem = match a.local {
                "mode" if !matches!(v, "Enhanced" | "Preserved" | "Enhance" | "Preserve") => {
                    "not Enhanced or Preserved"
                }
                "threshold" if !real(v) => "not a real number",
                "origin" if v != "NONE" && !uri_reference(v) => "neither NONE nor a URI",
                _ => continue,
            };
            self.add(Kind::InformationValue, at, || {
                format!("{} {}=\"{}\": {problem}", label(), clip(a.qname), clip(raw))
            });
        }
    }

    /// smpte:backgroundImage and its position attributes, on any element
    /// (§5.5.2 to §5.5.5).
    fn background(
        &mut self,
        at: usize,
        label: &dyn Fn() -> String,
        qname: &str,
        local: &str,
        raw: &str,
    ) {
        let v = raw.trim_matches(lwsp);
        let what = || format!("{} {}=\"{}\"", label(), clip(qname), clip(raw));
        let problem = match local {
            "backgroundImage" => {
                if v == "none" {
                    return;
                }
                let uri = uri_specification(v);
                if uri.is_empty() || !uri_reference(uri) {
                    Some("neither none nor a URI")
                } else if let Some((_, fragment)) = uri.split_once('#') {
                    // §5.5.5: a URI with a #fragment names an element of
                    // this document, wherever the # is; no file name to
                    // check.
                    if self.refs.len() >= MAX_REFS {
                        self.refs_full = true;
                    } else {
                        self.refs.push((at, fragment.to_string()));
                    }
                    None
                } else {
                    if !png_extension(uri) {
                        let w = what();
                        self.add(Kind::BackgroundExtension, at, || {
                            format!("{w}: the file name does not end in .png")
                        });
                    }
                    None
                }
            }
            "backgroundImageHorizontal" => (!position(v, &["left", "center", "right", "inherit"]))
                .then_some("not a <percentage>, a <length>, left, center, right or inherit"),
            "backgroundImageVertical" => {
                (!position(v, &["left", "center", "right", "top", "bottom", "inherit"]))
                    .then_some("not a <percentage>, a <length>, a position keyword or inherit")
            }
            _ => None,
        };
        if let Some(p) = problem {
            let w = what();
            self.add(Kind::BackgroundValue, at, || format!("{w}: {p}"));
        }
    }

    /// Text, a CDATA section or a character reference, as the characters it
    /// stands for.
    pub fn text(&mut self, s: &str) {
        let depth = self.stack.len();
        if let Some(enc) = self.encoded.as_mut() {
            if enc.depth == depth {
                if let Some(b) = enc.base64.as_mut() {
                    for c in s.chars() {
                        b.push(c);
                        if b.bad.is_some() {
                            break;
                        }
                    }
                }
            }
        }
    }

    /// The element last started ends.
    pub fn end(&mut self) {
        let depth = self.stack.len();
        self.stack.pop();
        let Some(enc) = self.encoded.take_if(|e| e.depth == depth) else {
            return;
        };
        let Some(b) = enc.base64 else {
            return;
        };
        let problem = b.problem().or_else(|| {
            (enc.png && !enc.child && !b.head.starts_with(&PNG_SIGNATURE))
                .then(|| "the data does not start with the PNG signature".to_string())
        });
        if let Some(p) = problem {
            let l = enc.label;
            self.add(Kind::Encoded, enc.at, || format!("{l}: {p}"));
        }
    }

    /// The findings, in a fixed order.
    pub fn finish(mut self) -> Vec<Finding<St2052_1Edition>> {
        let refs = std::mem::take(&mut self.refs);
        for (at, id) in refs {
            // The name of the element the id is on, if any.
            let name = match self.ids.get(&id) {
                None if self.ids_full => continue,
                None => None,
                Some((_, true)) => continue,
                Some((name, false)) => Some(name.clone()),
            };
            self.add(Kind::BackgroundReference, at, || {
                let id = clip(&id);
                match name {
                    None => format!("smpte:backgroundImage #{id}: no element has the xml:id {id}"),
                    Some(name) => format!(
                        "smpte:backgroundImage #{id}: {id} is a {name} element, not smpte:image"
                    ),
                }
            });
        }
        if let (Some(at), false) = (self.tt, self.profile) {
            self.add(Kind::Profile, at, || {
                format!("<tt>: neither ttp:profile nor a ttp:profile element names {DESIGNATOR}")
            });
        }
        self.found
            .into_iter()
            .map(|(kind, p)| Finding {
                rule: kind.rule(),
                message: kind.message().to_string(),
                places: p.shown,
                total: p.total,
            })
            .collect()
    }
}

fn lwsp(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// The URI of a <uri-specification> (XSL 1.1 §5.11: url( ), the URI
/// optionally in quotes), or the value itself when it is a bare URI.
fn uri_specification(v: &str) -> &str {
    let Some(inner) = v.strip_prefix("url(").and_then(|r| r.strip_suffix(')')) else {
        return v;
    };
    let inner = inner.trim_matches(lwsp);
    for q in ['"', '\''] {
        if let Some(i) = inner.strip_prefix(q).and_then(|r| r.strip_suffix(q)) {
            return i;
        }
    }
    inner
}

/// Whether `s` can be a URI reference (RFC 2396): no character a URI does
/// not hold, at most one #, and each % followed by two hexadecimal digits.
/// Characters outside ASCII are taken, as XML Schema's anyURI escapes them.
fn uri_reference(s: &str) -> bool {
    let b = s.as_bytes();
    let mut hashes = 0;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                if !(b.get(i + 1).is_some_and(u8::is_ascii_hexdigit)
                    && b.get(i + 2).is_some_and(u8::is_ascii_hexdigit))
                {
                    return false;
                }
                i += 2;
            }
            b'#' => hashes += 1,
            c if c.is_ascii_alphanumeric() => {}
            b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' | b';' | b'/' | b'?'
            | b':' | b'@' | b'&' | b'=' | b'+' | b'$' | b',' | b'[' | b']' => {}
            c if c >= 0x80 => {}
            _ => return false,
        }
        i += 1;
    }
    hashes <= 1
}

/// Whether the last path segment of `uri` (its query and fragment taken
/// off) ends in .png, in any case.
fn png_extension(uri: &str) -> bool {
    let path = uri.split(['?', '#']).next().unwrap_or_default();
    let last = path.rsplit('/').next().unwrap_or_default();
    last.len() > 4
        && last
            .get(last.len() - 4..)
            .is_some_and(|e| e.eq_ignore_ascii_case(".png"))
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// A TTML number (§8.3.9 of TTML 1.0): an optional sign, digits, or
/// digits* "." digits+.
fn number(s: &str) -> bool {
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    match s.split_once('.') {
        None => digits(s),
        Some((w, f)) => (w.is_empty() || digits(w)) && digits(f),
    }
}

/// A <percentage>, a <length> (a TTML unit or an XSL 1.1 absolute one) or
/// one of `keywords`.
fn position(v: &str, keywords: &[&str]) -> bool {
    if keywords.contains(&v) {
        return true;
    }
    if let Some(n) = v.strip_suffix('%') {
        return number(n);
    }
    ["px", "em", "cm", "mm", "in", "pt", "pc", "c"]
        .iter()
        .any(|u| v.strip_suffix(u).is_some_and(number))
}

/// A real number: an optional sign, digits with an optional decimal point
/// (or a point and digits), an optional exponent.
fn real(v: &str) -> bool {
    let (mantissa, exp) = match v.find(['e', 'E']) {
        Some(i) => (&v[..i], Some(&v[i + 1..])),
        None => (v, None),
    };
    let m = mantissa.strip_prefix(['+', '-']).unwrap_or(mantissa);
    let m_ok = match m.split_once('.') {
        None => digits(m),
        Some((w, f)) => (digits(w) && (f.is_empty() || digits(f))) || (w.is_empty() && digits(f)),
    };
    m_ok && exp.is_none_or(|e| digits(e.strip_prefix(['+', '-']).unwrap_or(e)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::st2067_2::St2067_2Edition::{self, V2013, V2016};
    use crate::diagnostics::Severity;

    const REGXML: &str = "<ns1:DCTimedTextDescriptor><ns2:NamespaceURI>urn:x</ns2:NamespaceURI></ns1:DCTimedTextDescriptor>";

    /// A SMPTE-TT document with `head` and `body`, and `tt` attributes.
    fn doc(tt: &str, head: &str, body: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttp="http://www.w3.org/ns/ttml#parameter" xmlns:smpte="{SMPTE_TT_NS}" xml:lang="en" {tt}>
<head>{head}</head>
<body>{body}</body>
</tt>"#
        )
    }

    fn profiled(head: &str, body: &str) -> String {
        doc(&format!("ttp:profile=\"{DESIGNATOR}\""), head, body)
    }

    /// The SMPTE-TT findings (not the TTML 1.0 ones): code, severity,
    /// detail.
    fn found(d: &str, ed: St2067_2Edition) -> Vec<(String, Severity, String)> {
        crate::mxf::ttml::check_timed_text_document(
            d.as_bytes(),
            REGXML,
            std::path::Path::new("/tt.mxf"),
            ed,
        )
        .into_iter()
        .filter(|i| i.code.starts_with("ST2052-1") && !i.code.contains("/Ttml"))
        .map(|i| (i.code, i.severity, i.detail.unwrap_or_default()))
        .collect()
    }

    fn codes(d: &str) -> Vec<String> {
        found(d, V2013).into_iter().map(|f| f.0).collect()
    }

    const IMAGE: &str = r#"<metadata><smpte:image xml:id="i1" imagetype="PNG" encoding="Base64">
  iVBORw0KGgoAAAAN
</smpte:image></metadata>"#;

    #[test]
    fn a_conforming_document_has_no_findings() {
        let head = format!(
            r#"<smpte:information origin="NONE" mode="Preserved" threshold="0.05"/><metadata><smpte:data encoding="BASE64" datatype="x-a">AAAA</smpte:data></metadata>{IMAGE}"#
        );
        let body = r##"<div smpte:backgroundImage="#i1" smpte:backgroundImageHorizontal="10px" smpte:backgroundImageVertical="top"/><div smpte:backgroundImage="url(a.PNG)"/>"##;
        let d = profiled(&head, body);
        assert_eq!(codes(&d), Vec::<String>::new());
        // Under the profile element too; and nothing of this under 2016.
        let element = doc(
            "",
            &format!("<ttp:profile use=\" {DESIGNATOR} \"/>{head}"),
            body,
        );
        assert_eq!(codes(&element), Vec::<String>::new());
        assert!(found(&doc("", "", ""), V2016).is_empty());
    }

    #[test]
    fn the_profile_designator_is_a_warning() {
        let f = found(&doc("", "", ""), V2013);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].0, "ST2052-1:2010:5.8/ProfileDesignator");
        assert_eq!(f[0].1, Severity::Warning);
    }

    #[test]
    fn placement() {
        let data = r#"<smpte:data encoding="Base64" datatype="x-a">AAAA</smpte:data>"#;
        // In head, or in metadata anywhere: either clause.
        assert!(codes(&profiled(data, "")).is_empty());
        let in_div = format!("<div><metadata>{data}</metadata></div>");
        assert!(codes(&profiled("", &in_div)).is_empty());
        // In neither place, or twice.
        let in_p = format!("<div><p>x{data}</p></div>");
        assert_eq!(
            codes(&profiled("", &in_p)),
            ["ST2052-1:2010:5.7.2.1/DataPlacement"]
        );
        let twice = format!("<metadata>{data}{data}</metadata>");
        assert_eq!(
            codes(&profiled(&twice, "")),
            ["ST2052-1:2010:5.7.2.1/DataPlacement"]
        );
        // smpte:image only in a TTML metadata element.
        let bare = r#"<smpte:image imagetype="PNG" encoding="Base64">iVBORw0KGgo=</smpte:image>"#;
        assert_eq!(
            codes(&profiled(bare, "")),
            ["ST2052-1:2010:5.7.3.1/ImagePlacement"]
        );
        let foreign = format!("<metadata><x:y xmlns:x=\"urn:x\">{bare}</x:y></metadata>");
        assert_eq!(
            codes(&profiled(&foreign, "")),
            ["ST2052-1:2010:5.7.3.1/ImagePlacement"]
        );
        // smpte:information in head (or its metadata), once.
        let info = r#"<smpte:information mode="Enhanced"/>"#;
        assert!(codes(&profiled(&format!("<metadata>{info}</metadata>"), "")).is_empty());
        let in_body = format!("<div><metadata>{info}</metadata></div>");
        assert_eq!(
            codes(&profiled("", &in_body)),
            ["ST2052-1:2010:5.7.4.1/InformationPlacement"]
        );
        assert_eq!(
            codes(&profiled(&format!("{info}{info}"), "")),
            ["ST2052-1:2010:5.7.4.1/InformationPlacement"]
        );
    }

    #[test]
    fn encoded_content() {
        let enc = "ST2052-1:2010:5.7.2/EncodedContentInvalid";
        let image = |attrs: &str, text: &str| {
            profiled(
                &format!("<metadata><smpte:image {attrs}>{text}</smpte:image></metadata>"),
                "",
            )
        };
        let ok = r#"imagetype="PNG" encoding="Base64""#;
        assert!(codes(&image(ok, "iVBORw0KGgo=")).is_empty());
        // Character references stand for their characters.
        assert!(codes(&image(ok, "iVBORw0K&#x47;go=")).is_empty());
        for (attrs, text) in [
            (ok, "iVBORw0KGgo"),
            (ok, "iVBORw0K!go="),
            (ok, "AAAAAAAAAAAA"),
            (ok, "iVBORw0K<b/>Ggo="),
            (r#"imagetype="JPEG" encoding="Base64""#, "iVBORw0KGgo="),
            (r#"imagetype="PNG" encoding="hex""#, "89504E47"),
        ] {
            assert_eq!(codes(&image(attrs, text)), [enc], "{attrs} {text}");
        }
        // Without encoding, the text is not read.
        assert!(codes(&image(r#"imagetype="PNG""#, "?")).is_empty());
        let detail = &found(&image(ok, "AAA"), V2013)[0].2;
        assert!(detail.contains("not a multiple of four"), "{detail}");
    }

    #[test]
    fn information_values() {
        let info = |attrs: &str| profiled(&format!("<smpte:information {attrs}/>"), "");
        assert!(codes(&info(
            r#"mode="Preserve" threshold="5E-2" origin="http://x/608""#
        ))
        .is_empty());
        for bad in [
            r#"mode="Fast""#,
            r#"threshold="1/20""#,
            r#"origin="not a uri""#,
        ] {
            assert_eq!(
                codes(&info(bad)),
                ["ST2052-1:2010:5.7.4.1/InformationValueInvalid"],
                "{bad}"
            );
        }
    }

    #[test]
    fn background_images() {
        let div = |attrs: &str| profiled(IMAGE, &format!("<div {attrs}/>"));
        let value = "ST2052-1:2010:5.5.2/BackgroundImageValueInvalid";
        for bad in [
            r#"smpte:backgroundImage="""#,
            r#"smpte:backgroundImage="my image.png""#,
            r#"smpte:backgroundImageHorizontal="middle""#,
            r#"smpte:backgroundImageVertical="10""#,
        ] {
            assert_eq!(codes(&div(bad)), [value], "{bad}");
        }
        assert!(codes(&div(
            r#"smpte:backgroundImage="none" smpte:backgroundImageVertical="-5%""#
        ))
        .is_empty());
        let reference = "ST2052-1:2010:5.5.5/BackgroundImageReference";
        assert_eq!(
            codes(&div(r##"smpte:backgroundImage="#nothing""##)),
            [reference]
        );
        let not_image = profiled(IMAGE, r##"<div xml:id="d1" smpte:backgroundImage="#d1"/>"##);
        let f = found(&not_image, V2013);
        assert_eq!(f[0].0, reference);
        assert!(f[0].2.contains("d1 is a div element"), "{}", f[0].2);
        // A # anywhere makes it a reference into the document (§5.5.5), so
        // the file name is not checked.
        assert_eq!(
            codes(&div(r##"smpte:backgroundImage="a.jpg#nothing""##)),
            [reference]
        );
        assert!(codes(&div(r##"smpte:backgroundImage="other.jpg#i1""##)).is_empty());
        let extension = "ST2052-1:2010:5.5.5/BackgroundImageExtension";
        for bad in [
            "a.jpg",
            "urn:uuid:5b0a4c39-6a41-5bd5-8b66-23b4ed4a3c2d",
            "a.png/b",
        ] {
            assert_eq!(
                codes(&div(&format!("smpte:backgroundImage=\"{bad}\""))),
                [extension],
                "{bad}"
            );
        }
    }

    #[test]
    fn hostile_documents_stay_bounded() {
        // Many references and ids, deep nesting of foreign elements, a long
        // Base64 text: read once, places capped.
        let mut body = String::new();
        for i in 0..20_000 {
            body.push_str(&format!(
                "<div xml:id=\"d{i}\" smpte:backgroundImage=\"#d{i}\"/>"
            ));
        }
        let f = found(&profiled("", &body), V2013);
        assert_eq!(f.len(), 1);
        assert!(f[0].2.contains("and 19995 more"), "{}", f[0].2);
        let long = "A".repeat(4_000_000);
        let d = profiled(
            &format!("<metadata><smpte:data encoding=\"Base64\" datatype=\"x\">{long}</smpte:data></metadata>"),
            "",
        );
        assert!(codes(&d).is_empty());
    }

    #[test]
    fn base64_is_read_as_it_comes() {
        let read = |s: &str| {
            let mut b = Base64::default();
            for c in s.chars() {
                b.push(c);
            }
            b
        };
        let png = read("iVBORw0K\n  Ggo=");
        assert_eq!(png.problem(), None);
        assert_eq!(png.head, PNG_SIGNATURE);
        assert!(read("AAA").problem().is_some());
        assert!(read("AA=A").problem().is_some());
        assert!(read("A===").problem().is_some());
        assert!(read("AA!A").problem().is_some());
        assert_eq!(read("").problem(), None);
        assert_eq!(read("AB==").problem(), None);
    }

    #[test]
    fn values() {
        assert!(uri_reference("a.png"));
        assert!(uri_reference("urn:uuid:1234#x"));
        assert!(uri_reference("caf%C3%A9.png"));
        assert!(!uri_reference("my image.png"));
        assert!(!uri_reference("a#b#c"));
        assert!(!uri_reference("50%.png"));
        assert_eq!(uri_specification("url( \"a.png\" )"), "a.png");
        assert!(png_extension("dir/A.PNG?x=1"));
        assert!(!png_extension("urn:uuid:1234"));
        assert!(!png_extension(".png"));
        assert!(position("10%", &[]));
        assert!(position("-3.5px", &[]));
        assert!(position("2c", &[]));
        assert!(!position("middle", &["left"]));
        assert!(real("0.05"));
        assert!(real(".05"));
        assert!(real("5E-2"));
        assert!(!real("NaN"));
        assert!(!real("1/20"));
    }
}
