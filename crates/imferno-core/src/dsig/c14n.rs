//! Canonical XML 1.0 (W3C REC-xml-c14n-20010315), inclusive, of the two
//! node-sets an enveloped XML signature needs:
//!
//! - the whole document without the `Signature` child of the root element
//!   (a same-document Reference `URI=""` followed by the
//!   enveloped-signature transform), and
//! - the `SignedInfo` element of that `Signature`, with what it inherits
//!   (namespace declarations and `xml:*` attributes of its ancestors).
//!
//! One pass over the text, linear in its size: namespace bindings are kept
//! as a stack per prefix, so finding the binding of a prefix in the parent
//! costs O(1). Element nesting is limited to [`super::MAX_DEPTH`].
//!
//! Not supported (an [`C14nError::Unsupported`], never a wrong result): a
//! document type declaration with an internal subset (its entity and
//! default attribute declarations would change the canonical form) and
//! references to entities other than the five predefined ones.

use quick_xml::events::{BytesStart, Event};
use std::collections::HashMap;

/// The namespace of XML Signature.
pub(crate) const DSIG_NS: &str = "http://www.w3.org/2000/09/xmldsig#";
/// The namespace bound to the `xml` prefix.
const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";

/// Why a document could not be canonicalized.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum C14nError {
    /// Not well-formed XML, or not namespace-well-formed.
    Malformed(String),
    /// Well-formed, but uses something this canonicalizer does not do.
    Unsupported(String),
    /// Elements nest deeper than [`super::MAX_DEPTH`].
    TooDeep,
    /// The element to canonicalize is not there.
    NotFound(&'static str),
}

impl std::fmt::Display for C14nError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed(m) => write!(f, "the XML is not well-formed: {m}"),
            Self::Unsupported(m) => write!(f, "{m}"),
            Self::TooDeep => write!(
                f,
                "its elements nest deeper than {} levels",
                super::MAX_DEPTH
            ),
            Self::NotFound(what) => write!(f, "it has no {what}"),
        }
    }
}

/// Which nodes are canonicalized.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Select {
    /// The document without the first `ds:Signature` child of the root.
    DocumentWithoutSignature,
    /// The first `ds:SignedInfo` child of the first `ds:Signature` child
    /// of the root.
    SignedInfo,
}

/// The canonical form, without comments, of the document `xml` without
/// the `Signature` child of its root element: what an enveloped signature
/// with `Reference URI=""` digests.
#[cfg(test)]
pub(crate) fn document_without_signature(xml: &str) -> Result<Vec<u8>, C14nError> {
    canonicalize(xml, Select::DocumentWithoutSignature, false, None)
}

/// [`document_without_signature`], the `Signature` child of the root in
/// namespace `signature_ns` rather than the XML Signature namespace (see
/// [`super::DsigForm::signature_ns`]).
pub(crate) fn document_without_signature_in(
    xml: &str,
    signature_ns: Option<&str>,
) -> Result<Vec<u8>, C14nError> {
    canonicalize(xml, Select::DocumentWithoutSignature, false, signature_ns)
}

/// The canonical form of the `SignedInfo` of the `Signature` child of the
/// root element of `xml`, with comments when `with_comments`.
#[cfg(test)]
pub(crate) fn signed_info(xml: &str, with_comments: bool) -> Result<Vec<u8>, C14nError> {
    canonicalize(xml, Select::SignedInfo, with_comments, None)
}

/// [`signed_info`] of a `Signature` in namespace `signature_ns` (see
/// [`document_without_signature_in`]).
pub(crate) fn signed_info_in(
    xml: &str,
    with_comments: bool,
    signature_ns: Option<&str>,
) -> Result<Vec<u8>, C14nError> {
    canonicalize(xml, Select::SignedInfo, with_comments, signature_ns)
}

/// Namespace bindings in scope: per prefix (`""` for the default
/// namespace) a stack of values, and per open element the prefixes it
/// declared.
#[derive(Default)]
struct Scope {
    bindings: HashMap<String, Vec<String>>,
    declared: Vec<Vec<String>>,
    /// The `xml:*` attributes of each open element, for the apex of a
    /// subset to inherit.
    xml_attrs: Vec<Vec<(String, String)>>,
}

impl Scope {
    fn get(&self, prefix: &str) -> Option<&str> {
        self.bindings
            .get(prefix)
            .and_then(|v| v.last())
            .map(String::as_str)
    }

    fn push(&mut self, decls: &[(String, String)], xml_attrs: Vec<(String, String)>) {
        for (p, v) in decls {
            self.bindings.entry(p.clone()).or_default().push(v.clone());
        }
        self.declared
            .push(decls.iter().map(|(p, _)| p.clone()).collect());
        self.xml_attrs.push(xml_attrs);
    }

    fn pop(&mut self) {
        for p in self.declared.pop().unwrap_or_default() {
            if let Some(v) = self.bindings.get_mut(&p) {
                v.pop();
            }
        }
        self.xml_attrs.pop();
    }

    /// The namespace of an element name with `prefix`: without one, the
    /// default namespace (`""` when there is none).
    fn element_ns(&self, prefix: Option<&str>) -> Result<String, C14nError> {
        match prefix {
            None => Ok(self.get("").unwrap_or("").to_string()),
            p => self.resolve(p),
        }
    }

    /// The namespace of an attribute name with `prefix` (`None` for an
    /// attribute without one, which is in no namespace).
    fn resolve(&self, prefix: Option<&str>) -> Result<String, C14nError> {
        match prefix {
            None => Ok(String::new()),
            Some("xml") => Ok(XML_NS.to_string()),
            Some(p) => match self.get(p) {
                Some(v) if !v.is_empty() => Ok(v.to_string()),
                _ => Err(C14nError::Malformed(format!(
                    "the namespace prefix '{p}' is not declared"
                ))),
            },
        }
    }
}

/// The namespaces of the elements of a document, for [`super::read`].
#[derive(Default)]
pub(super) struct ElementNs(Scope);

impl ElementNs {
    /// Open the element `e`: take in its namespace declarations and give
    /// its namespace (`""` for none). `Err` for a malformed attribute or
    /// an undeclared prefix.
    pub(super) fn open(&mut self, e: &BytesStart<'_>) -> Result<String, C14nError> {
        let (decls, _) = read_attrs(e)?;
        self.0.push(&decls, Vec::new());
        let qname = e.name().as_ref().to_string();
        self.0.element_ns(split_qname(&qname).0)
    }

    /// Close the element opened last.
    pub(super) fn close(&mut self) {
        self.0.pop();
    }
}

/// A namespace declaration: prefix (`""` for the default namespace) and
/// value.
type NsDecl = (String, String);

/// One attribute of an element, read.
struct Attr {
    qname: String,
    prefix: Option<String>,
    local: String,
    value: String,
}

fn split_qname(q: &str) -> (Option<&str>, &str) {
    match q.split_once(':') {
        Some((p, l)) => (Some(p), l),
        None => (None, q),
    }
}

/// The attributes of `e`: namespace declarations (prefix, value) and the
/// others, with their values normalized as XML 1.0 §3.3.3 does for CDATA
/// attributes.
fn read_attrs(e: &BytesStart<'_>) -> Result<(Vec<NsDecl>, Vec<Attr>), C14nError> {
    let mut decls = Vec::new();
    let mut attrs = Vec::new();
    for a in e.attributes() {
        let a = a.map_err(|err| C14nError::Malformed(err.to_string()))?;
        let qname = a.key.as_ref().to_string();
        let value = attr_value(&a.value)?;
        if qname == "xmlns" {
            decls.push((String::new(), value));
        } else if let Some(p) = qname.strip_prefix("xmlns:") {
            decls.push((p.to_string(), value));
        } else {
            let (prefix, local) = split_qname(&qname);
            attrs.push(Attr {
                prefix: prefix.map(str::to_string),
                local: local.to_string(),
                qname: qname.clone(),
                value,
            });
        }
    }
    Ok((decls, attrs))
}

/// The character a reference (`amp`, `#38`, `#x26`) stands for.
fn resolve_ref(name: &str) -> Result<char, C14nError> {
    let code = if let Some(hex) = name.strip_prefix("#x") {
        u32::from_str_radix(hex, 16).ok()
    } else if let Some(dec) = name.strip_prefix('#') {
        dec.parse::<u32>().ok()
    } else {
        return match name {
            "amp" => Ok('&'),
            "lt" => Ok('<'),
            "gt" => Ok('>'),
            "quot" => Ok('"'),
            "apos" => Ok('\''),
            _ => Err(C14nError::Unsupported(format!(
                "it refers to the entity '&{name};', which is not one of the predefined entities"
            ))),
        };
    };
    code.and_then(char::from_u32)
        .ok_or_else(|| C14nError::Malformed(format!("bad character reference '&{name};'")))
}

/// Replace the references in `raw` by their characters; when
/// `normalize_ws`, a literal tab, line feed or carriage return becomes a
/// space first (attribute-value normalization, XML 1.0 §3.3.3).
fn unescape(raw: &str, normalize_ws: bool) -> Result<String, C14nError> {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(i) = rest.find(['&', '\t', '\n', '\r']) {
        out.push_str(&rest[..i]);
        let c = rest[i..].chars().next().unwrap_or('&');
        if c == '&' {
            let end = rest[i..]
                .find(';')
                .ok_or_else(|| C14nError::Malformed("unterminated reference".into()))?;
            out.push(resolve_ref(&rest[i + 1..i + end])?);
            rest = &rest[i + end + 1..];
        } else {
            out.push(if normalize_ws { ' ' } else { c });
            rest = &rest[i + 1..];
        }
    }
    out.push_str(rest);
    Ok(out)
}

fn attr_value(raw: &str) -> Result<String, C14nError> {
    unescape(raw, true)
}

/// Text content with its references replaced.
pub(crate) fn text_value(raw: &str) -> Result<String, C14nError> {
    unescape(raw, false)
}

fn escape_text(s: &str, out: &mut Vec<u8>) {
    for c in s.chars() {
        match c {
            '&' => out.extend_from_slice(b"&amp;"),
            '<' => out.extend_from_slice(b"&lt;"),
            '>' => out.extend_from_slice(b"&gt;"),
            '\r' => out.extend_from_slice(b"&#xD;"),
            c => {
                let mut b = [0u8; 4];
                out.extend_from_slice(c.encode_utf8(&mut b).as_bytes());
            }
        }
    }
}

fn escape_attr(s: &str, out: &mut Vec<u8>) {
    for c in s.chars() {
        match c {
            '&' => out.extend_from_slice(b"&amp;"),
            '<' => out.extend_from_slice(b"&lt;"),
            '"' => out.extend_from_slice(b"&quot;"),
            '\t' => out.extend_from_slice(b"&#x9;"),
            '\n' => out.extend_from_slice(b"&#xA;"),
            '\r' => out.extend_from_slice(b"&#xD;"),
            c => {
                let mut b = [0u8; 4];
                out.extend_from_slice(c.encode_utf8(&mut b).as_bytes());
            }
        }
    }
}

/// `xml` with its line ends normalized (XML 1.0 §2.11) and a byte order
/// mark removed.
fn normalize_line_ends(xml: &str) -> std::borrow::Cow<'_, str> {
    let xml = xml.strip_prefix('\u{feff}').unwrap_or(xml);
    if !xml.contains('\r') {
        return xml.into();
    }
    xml.replace("\r\n", "\n").replace('\r', "\n").into()
}

fn canonicalize(
    xml: &str,
    select: Select,
    with_comments: bool,
    signature_ns: Option<&str>,
) -> Result<Vec<u8>, C14nError> {
    let text = normalize_line_ends(xml);
    let mut reader = quick_xml::Reader::from_str(&text);
    reader.config_mut().expand_empty_elements = true;
    let mut out = Vec::with_capacity(text.len());
    let mut scope = Scope::default();
    // Open elements, with whether each is output.
    let mut open: Vec<bool> = Vec::new();
    // Document mode: the root element was closed.
    let mut root_done = false;
    // The depth of the Signature element being looked into or excluded
    // (2), and whether it and its SignedInfo were found.
    let mut signature_found = false;
    let mut signed_info_found = false;
    let mut signature_open = false;
    loop {
        let event = reader
            .read_event()
            .map_err(|e| C14nError::Malformed(e.to_string()))?;
        let depth = open.len();
        // Whether the parent of this node is output (for text and the
        // like: whether the node itself is).
        let in_output = open.last().copied().unwrap_or(false);
        match event {
            Event::Start(e) => {
                if depth >= super::MAX_DEPTH {
                    return Err(C14nError::TooDeep);
                }
                let qname = e.name().as_ref().to_string();
                let (decls, attrs) = read_attrs(&e)?;
                // The parent's bindings of the prefixes this element
                // declares, before they are pushed.
                let parent_values: Vec<Option<String>> = decls
                    .iter()
                    .map(|(p, _)| scope.get(p).map(str::to_string))
                    .collect();
                let xml_attrs: Vec<(String, String)> = attrs
                    .iter()
                    .filter(|a| a.prefix.as_deref() == Some("xml"))
                    .map(|a| (a.local.clone(), a.value.clone()))
                    .collect();
                scope.push(&decls, xml_attrs);
                let (prefix, local) = split_qname(&qname);
                let ns = scope.element_ns(prefix)?;
                let is_dsig = |name: &str| {
                    local == name
                        && (ns == DSIG_NS
                            || (name == "Signature" && Some(ns.as_str()) == signature_ns))
                };
                let output = match select {
                    Select::DocumentWithoutSignature => {
                        if depth == 0 {
                            true
                        } else if depth == 1 && !signature_found && is_dsig("Signature") {
                            signature_found = true;
                            false
                        } else {
                            in_output
                        }
                    }
                    Select::SignedInfo => {
                        if depth == 1 && !signature_found && is_dsig("Signature") {
                            signature_found = true;
                            signature_open = true;
                            false
                        } else if depth == 2
                            && signature_open
                            && !signed_info_found
                            && is_dsig("SignedInfo")
                        {
                            signed_info_found = true;
                            true
                        } else {
                            in_output
                        }
                    }
                };
                if output {
                    let apex = !in_output;
                    write_start(
                        &qname,
                        &decls,
                        &parent_values,
                        &attrs,
                        apex,
                        &scope,
                        &mut out,
                    )?;
                }
                open.push(output);
            }
            Event::End(e) => {
                if open.pop() == Some(true) {
                    out.extend_from_slice(b"</");
                    out.extend_from_slice(e.name().as_ref().as_bytes());
                    out.push(b'>');
                }
                scope.pop();
                if open.len() == 1 {
                    signature_open = false;
                }
                if open.is_empty() {
                    root_done = true;
                }
            }
            Event::Text(e) => {
                if in_output {
                    escape_text(&text_value(&e)?, &mut out);
                }
            }
            Event::GeneralRef(e) => {
                if depth == 0 {
                    return Err(C14nError::Malformed(
                        "a reference outside the root element".into(),
                    ));
                }
                let c = resolve_ref(&e)?;
                if in_output {
                    escape_text(c.encode_utf8(&mut [0u8; 4]), &mut out);
                }
            }
            Event::CData(e) => {
                if in_output {
                    escape_text(&e, &mut out);
                }
            }
            Event::Comment(e) => {
                if with_comments {
                    let body: &str = &e;
                    misc(select, depth, in_output, root_done, &mut out, |o| {
                        o.extend_from_slice(b"<!--");
                        o.extend_from_slice(body.as_bytes());
                        o.extend_from_slice(b"-->");
                    });
                }
            }
            Event::PI(e) => {
                let target = e.target().to_string();
                let data = e
                    .content()
                    .trim_start_matches([' ', '\t', '\n'])
                    .to_string();
                misc(select, depth, in_output, root_done, &mut out, |o| {
                    o.extend_from_slice(b"<?");
                    o.extend_from_slice(target.as_bytes());
                    if !data.is_empty() {
                        o.push(b' ');
                        o.extend_from_slice(data.as_bytes());
                    }
                    o.extend_from_slice(b"?>");
                });
            }
            Event::DocType(e) => {
                if e.contains('[') {
                    return Err(C14nError::Unsupported(
                        "it has a document type declaration with an internal subset".into(),
                    ));
                }
            }
            Event::Decl(_) => {}
            Event::Empty(_) => {
                return Err(C14nError::Malformed("an unexpanded empty element".into()))
            }
            Event::Eof => break,
        }
    }
    if !open.is_empty() || !root_done {
        return Err(C14nError::Malformed(
            "the root element is not closed".into(),
        ));
    }
    match select {
        Select::SignedInfo if !signed_info_found => Err(C14nError::NotFound("SignedInfo")),
        _ => Ok(out),
    }
}

/// A comment or processing instruction: inside the output it is written
/// as is; at the top level of the document (document mode only) it is
/// followed by a line feed before the root element and preceded by one
/// after it.
fn misc(
    select: Select,
    depth: usize,
    in_output: bool,
    root_done: bool,
    out: &mut Vec<u8>,
    write: impl FnOnce(&mut Vec<u8>),
) {
    if depth > 0 {
        if in_output {
            write(out);
        }
        return;
    }
    if select != Select::DocumentWithoutSignature {
        return;
    }
    if root_done {
        out.push(b'\n');
        write(out);
    } else {
        write(out);
        out.push(b'\n');
    }
}

/// Write the start tag of an output element: its namespace declarations
/// that its output parent does not already have (all bindings in scope at
/// the `apex` of the output), then its attributes in canonical order (with,
/// at the apex, the `xml:*` attributes it inherits).
#[allow(clippy::too_many_arguments)]
fn write_start(
    qname: &str,
    decls: &[(String, String)],
    parent_values: &[Option<String>],
    attrs: &[Attr],
    apex: bool,
    scope: &Scope,
    out: &mut Vec<u8>,
) -> Result<(), C14nError> {
    let mut ns: Vec<(&str, &str)> = if apex {
        scope
            .bindings
            .iter()
            .filter_map(|(p, v)| v.last().map(|v| (p.as_str(), v.as_str())))
            .filter(|(p, v)| !v.is_empty() && *p != "xml")
            .collect()
    } else {
        // An element can declare a prefix twice only in malformed XML;
        // the last declaration is the binding in scope.
        decls
            .iter()
            .zip(parent_values)
            .filter(|((p, v), parent)| {
                if p == "xml" || scope.get(p) != Some(v.as_str()) {
                    return false;
                }
                match parent.as_deref() {
                    // xmlns="" is output only to undo a default namespace.
                    None => !v.is_empty(),
                    Some(pv) => pv != v,
                }
            })
            .map(|((p, v), _)| (p.as_str(), v.as_str()))
            .collect()
    };
    ns.sort_unstable();
    ns.dedup();

    let mut sorted: Vec<(String, &str, &str, &str)> = Vec::with_capacity(attrs.len());
    for a in attrs {
        let uri = scope.resolve(a.prefix.as_deref())?;
        sorted.push((uri, a.local.as_str(), a.qname.as_str(), a.value.as_str()));
    }
    let mut inherited: Vec<(String, String)> = Vec::new();
    if apex {
        // The xml:* attributes of the ancestors, the nearest winning, that
        // the element does not have itself.
        let ancestors = &scope.xml_attrs[..scope.xml_attrs.len().saturating_sub(1)];
        for level in ancestors.iter().rev() {
            for (local, value) in level {
                let present = sorted.iter().any(|(u, l, _, _)| u == XML_NS && l == local)
                    || inherited.iter().any(|(l, _)| l == local);
                if !present {
                    inherited.push((local.clone(), value.clone()));
                }
            }
        }
    }
    let inherited_q: Vec<String> = inherited.iter().map(|(l, _)| format!("xml:{l}")).collect();
    for ((local, value), q) in inherited.iter().zip(&inherited_q) {
        sorted.push((XML_NS.to_string(), local, q, value));
    }
    sorted.sort_unstable_by(|a, b| (a.0.as_str(), a.1).cmp(&(b.0.as_str(), b.1)));

    out.push(b'<');
    out.extend_from_slice(qname.as_bytes());
    for (p, v) in ns {
        if p.is_empty() {
            out.extend_from_slice(b" xmlns=\"");
        } else {
            out.extend_from_slice(b" xmlns:");
            out.extend_from_slice(p.as_bytes());
            out.extend_from_slice(b"=\"");
        }
        escape_attr(v, out);
        out.push(b'"');
    }
    for (_, _, q, v) in sorted {
        out.push(b' ');
        out.extend_from_slice(q.as_bytes());
        out.extend_from_slice(b"=\"");
        escape_attr(v, out);
        out.push(b'"');
    }
    out.push(b'>');
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(xml: &str) -> String {
        String::from_utf8(document_without_signature(xml).unwrap()).unwrap()
    }

    fn si(xml: &str) -> String {
        String::from_utf8(signed_info(xml, false).unwrap()).unwrap()
    }

    // The examples of C14N 1.0 §3 (without comments), as far as they
    // need no DTD.

    #[test]
    fn w3c_3_1_pis_comments_and_outside_of_document_element() {
        let input = "<?xml version=\"1.0\"?>\n\n<?xml-stylesheet   href=\"doc.xsl\"\n   type=\"text/xsl\"   ?>\n\n<doc>Hello, world!<!-- Comment 1 --></doc>\n\n<?pi-without-data     ?>\n\n<!-- Comment 2 -->\n\n<!-- Comment 3 -->";
        assert_eq!(
            doc(input),
            "<?xml-stylesheet href=\"doc.xsl\"\n   type=\"text/xsl\"   ?>\n<doc>Hello, world!</doc>\n<?pi-without-data?>"
        );
        let with = String::from_utf8(
            canonicalize(input, Select::DocumentWithoutSignature, true, None).unwrap(),
        )
        .unwrap();
        assert_eq!(
            with,
            "<?xml-stylesheet href=\"doc.xsl\"\n   type=\"text/xsl\"   ?>\n<doc>Hello, world!<!-- Comment 1 --></doc>\n<?pi-without-data?>\n<!-- Comment 2 -->\n<!-- Comment 3 -->"
        );
    }

    #[test]
    fn w3c_3_2_whitespace_in_document_content() {
        let input = "<doc>\n   <clean>   </clean>\n   <dirty>   A   B   </dirty>\n   <mixed>\n      A\n      <clean>   </clean>\n      B\n      <dirty>   A   B   </dirty>\n      C\n   </mixed>\n</doc>";
        assert_eq!(doc(input), input);
    }

    #[test]
    fn w3c_3_3_start_and_end_tags() {
        let input = r#"<!DOCTYPE doc>
<doc>
   <e1   />
   <e2   ></e2>
   <e3   name = "elem3"   id="elem3"   />
   <e4   name="elem4"   id="elem4"   ></e4>
   <e5 a:attr="out" b:attr="sorted" attr2="all" attr="I'm"
      xmlns:b="http://www.ietf.org"
      xmlns:a="http://www.w3.org"
      xmlns="http://example.org"/>
   <e6 xmlns="" xmlns:a="http://www.w3.org">
      <e7 xmlns="http://www.ietf.org">
         <e8 xmlns="" xmlns:a="http://www.w3.org">
            <e9 xmlns="" xmlns:a="http://www.ietf.org"/>
         </e8>
      </e7>
   </e6>
</doc>"#;
        let expected = r#"<doc>
   <e1></e1>
   <e2></e2>
   <e3 id="elem3" name="elem3"></e3>
   <e4 id="elem4" name="elem4"></e4>
   <e5 xmlns="http://example.org" xmlns:a="http://www.w3.org" xmlns:b="http://www.ietf.org" attr="I'm" attr2="all" b:attr="sorted" a:attr="out"></e5>
   <e6 xmlns:a="http://www.w3.org">
      <e7 xmlns="http://www.ietf.org">
         <e8 xmlns="">
            <e9 xmlns:a="http://www.ietf.org"></e9>
         </e8>
      </e7>
   </e6>
</doc>"#;
        assert_eq!(doc(input), expected);
    }

    #[test]
    fn w3c_3_4_character_modifications_and_references() {
        let input = "<doc>\n   <text>First line&#x0d;&#10;Second line</text>\n   <value>&#x32;</value>\n   <compute><![CDATA[value>\"0\" && value<\"10\" ?\"valid\":\"error\"]]></compute>\n   <compute expr='value>\"0\" &amp;&amp; value&lt;\"10\" ?\"valid\":\"error\"'>valid</compute>\n   <norm attr=' &apos;   &#x20;&#13;&#xa;&#9;   &apos; '/>\n</doc>";
        let expected = "<doc>\n   <text>First line&#xD;\nSecond line</text>\n   <value>2</value>\n   <compute>value&gt;\"0\" &amp;&amp; value&lt;\"10\" ?\"valid\":\"error\"</compute>\n   <compute expr=\"value>&quot;0&quot; &amp;&amp; value&lt;&quot;10&quot; ?&quot;valid&quot;:&quot;error&quot;\">valid</compute>\n   <norm attr=\" '    &#xD;&#xA;&#x9;   ' \"></norm>\n</doc>";
        assert_eq!(doc(input), expected);
    }

    #[test]
    fn w3c_3_7_document_subset_inherits_namespaces_and_xml_attributes() {
        // The SignedInfo inherits the namespace declarations and xml:*
        // attributes of its ancestors; a declaration it repeats with the
        // same value is written once.
        let input = r#"<doc xmlns="http://www.ietf.org" xmlns:w3c="http://www.w3.org" xml:lang="en" xml:space="preserve"><ds:Signature xmlns:ds="http://www.w3.org/2000/09/xmldsig#" xml:lang="de"><ds:SignedInfo xmlns:w3c="http://www.w3.org" b="2" a="1"><ds:Reference URI=""/></ds:SignedInfo></ds:Signature></doc>"#;
        assert_eq!(
            si(input),
            r#"<ds:SignedInfo xmlns="http://www.ietf.org" xmlns:ds="http://www.w3.org/2000/09/xmldsig#" xmlns:w3c="http://www.w3.org" a="1" b="2" xml:lang="de" xml:space="preserve"><ds:Reference URI=""></ds:Reference></ds:SignedInfo>"#
        );
    }

    #[test]
    fn enveloped_signature_is_removed_and_line_ends_normalized() {
        let input = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Root xmlns=\"urn:r\" xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\">\r\n  <A>x\ry</A>\r\n  <ds:Signature><ds:SignedInfo/><Nested/></ds:Signature>\r\n</Root>\r\n";
        assert_eq!(
            doc(input),
            "<Root xmlns=\"urn:r\" xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\">\n  <A>x\ny</A>\n  \n</Root>"
        );
        assert_eq!(si(input), "<ds:SignedInfo xmlns=\"urn:r\" xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\"></ds:SignedInfo>");
    }

    #[test]
    fn only_a_signature_in_the_dsig_namespace_under_the_root_is_removed() {
        let input = r#"<R><Signature>keep</Signature><x:Signature xmlns:x="http://www.w3.org/2000/09/xmldsig#">drop</x:Signature><x:Signature xmlns:x="http://www.w3.org/2000/09/xmldsig#">second kept</x:Signature></R>"#;
        assert_eq!(
            doc(input),
            r#"<R><Signature>keep</Signature><x:Signature xmlns:x="http://www.w3.org/2000/09/xmldsig#">second kept</x:Signature></R>"#
        );
    }

    #[test]
    fn utf8_and_escapes_in_text_and_attributes() {
        let input = "<r a=\"&lt;&gt;&quot;&apos;\t\" b='\"'>&#169;&#x1F3AC;&gt;'\"</r>";
        assert_eq!(
            doc(input),
            "<r a=\"&lt;>&quot;' \" b=\"&quot;\">\u{a9}\u{1f3ac}&gt;'\"</r>"
        );
    }

    #[test]
    fn unsupported_and_malformed_input_is_an_error() {
        assert!(matches!(
            document_without_signature("<!DOCTYPE r [<!ENTITY e \"x\">]><r>&e;</r>"),
            Err(C14nError::Unsupported(_))
        ));
        assert!(matches!(
            document_without_signature("<r>&e;</r>"),
            Err(C14nError::Unsupported(_))
        ));
        assert!(matches!(
            document_without_signature("<p:r/>"),
            Err(C14nError::Malformed(_))
        ));
        assert!(matches!(
            document_without_signature("<r><a></r>"),
            Err(C14nError::Malformed(_))
        ));
        assert!(matches!(
            document_without_signature("<r>"),
            Err(C14nError::Malformed(_))
        ));
        assert_eq!(
            signed_info("<r/>", false),
            Err(C14nError::NotFound("SignedInfo"))
        );
        let deep = format!("<r>{}", "<a>".repeat(100_000));
        let start = std::time::Instant::now();
        assert_eq!(document_without_signature(&deep), Err(C14nError::TooDeep));
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
    }

    #[test]
    fn many_namespace_declarations_stay_linear() {
        // 2,000 prefixes on the root and 20,000 children: each child
        // writes nothing of them.
        let decls: String = (0..2000)
            .map(|i| format!(" xmlns:p{i}=\"urn:{i}\""))
            .collect();
        let xml = format!("<r{decls}>{}</r>", "<c/>".repeat(20_000));
        let start = std::time::Instant::now();
        let out = doc(&xml);
        assert!(out.ends_with("<c></c></r>"));
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
    }
}
