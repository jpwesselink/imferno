//! A small namespace-aware element tree of an OPL document: enough to read
//! the macros, their `xsi:type` and the QNames in it.

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

pub(crate) const XSI_NS: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// One element: its expanded name, attributes, children and text.
#[derive(Debug, Default)]
pub(crate) struct Element {
    pub ns: String,
    pub name: String,
    /// Attributes without a namespace, by local name.
    pub attrs: Vec<(String, String)>,
    /// The `xsi:type` value, resolved to (namespace, local name).
    pub xsi_type: Option<(String, String)>,
    /// The `xsi:type` value as written (`prefix:Local`).
    pub xsi_type_raw: Option<String>,
    pub children: Vec<Element>,
    pub text: String,
}

impl Element {
    /// The children named `name` in namespace `ns`.
    pub fn all<'a>(&'a self, ns: &'a str, name: &'a str) -> impl Iterator<Item = &'a Element> {
        self.children
            .iter()
            .filter(move |c| c.ns == ns && c.name == name)
    }

    /// The first child named `name` in namespace `ns`.
    pub fn first<'a>(&'a self, ns: &'a str, name: &'a str) -> Option<&'a Element> {
        self.all(ns, name).next()
    }

    /// The attribute without namespace named `name`.
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

fn split(qname: &str) -> (Option<&str>, &str) {
    match qname.split_once(':') {
        Some((p, l)) => (Some(p), l),
        None => (None, qname),
    }
}

fn lookup(scopes: &[Vec<(String, String)>], prefix: Option<&str>) -> Option<String> {
    let prefix = prefix.unwrap_or("");
    if prefix == "xml" {
        return Some("http://www.w3.org/XML/1998/namespace".into());
    }
    scopes
        .iter()
        .rev()
        .flat_map(|s| s.iter().rev())
        .find(|(p, _)| p == prefix)
        .map(|(_, uri)| uri.clone())
}

fn open(e: &BytesStart, scopes: &mut Vec<Vec<(String, String)>>) -> Option<Element> {
    let mut decls = Vec::new();
    let mut raw_attrs = Vec::new();
    for a in e.attributes().with_checks(false) {
        let a = a.ok()?;
        let key = a.key.as_ref().to_string();
        let value = a
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .ok()?
            .into_owned();
        if key == "xmlns" {
            decls.push((String::new(), value));
        } else if let Some(p) = key.strip_prefix("xmlns:") {
            decls.push((p.to_string(), value));
        } else {
            raw_attrs.push((key, value));
        }
    }
    scopes.push(decls);
    let qname = e.name().as_ref().to_string();
    let (prefix, local) = split(&qname);
    let mut el = Element {
        ns: lookup(scopes, prefix).unwrap_or_default(),
        name: local.to_string(),
        ..Default::default()
    };
    for (key, value) in raw_attrs {
        match split(&key) {
            (None, local) => el.attrs.push((local.to_string(), value)),
            (Some(p), "type") if lookup(scopes, Some(p)).as_deref() == Some(XSI_NS) => {
                let (tp, tl) = split(value.trim());
                el.xsi_type = Some((lookup(scopes, tp).unwrap_or_default(), tl.to_string()));
                el.xsi_type_raw = Some(value.trim().to_string());
            }
            _ => {}
        }
    }
    Some(el)
}

/// How deep elements may nest. The tree and the walks over it are
/// recursive; deeper documents are not read, so they cannot overflow the
/// stack.
pub(crate) const MAX_DEPTH: usize = 256;

/// Why a document was not read.
#[derive(Debug, PartialEq)]
pub(crate) enum ParseError {
    /// Not well-formed (the schema pass reports that).
    Malformed,
    /// Elements nest deeper than [`MAX_DEPTH`].
    TooDeep,
}

/// Parse `xml` into its root element.
pub(crate) fn parse(xml: &str) -> Result<Element, ParseError> {
    let mut too_deep = false;
    parse_inner(xml, &mut too_deep).ok_or(if too_deep {
        ParseError::TooDeep
    } else {
        ParseError::Malformed
    })
}

fn parse_inner(xml: &str, too_deep: &mut bool) -> Option<Element> {
    let mut reader = Reader::from_str(xml);
    let mut scopes: Vec<Vec<(String, String)>> = Vec::new();
    let mut stack: Vec<Element> = Vec::new();
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) => {
                if stack.len() >= MAX_DEPTH {
                    *too_deep = true;
                    return None;
                }
                stack.push(open(&e, &mut scopes)?);
            }
            Event::Empty(e) => {
                let el = open(&e, &mut scopes)?;
                scopes.pop();
                match stack.last_mut() {
                    Some(parent) => parent.children.push(el),
                    None => return Some(el),
                }
            }
            Event::End(_) => {
                scopes.pop();
                let el = stack.pop()?;
                match stack.last_mut() {
                    Some(parent) => parent.children.push(el),
                    None => return Some(el),
                }
            }
            Event::Text(t) => {
                if let Some(cur) = stack.last_mut() {
                    cur.text.push_str(&t.xml10_content());
                }
            }
            Event::CData(t) => {
                if let Some(cur) = stack.last_mut() {
                    cur.text.push_str(&t.xml10_content());
                }
            }
            Event::GeneralRef(r) => {
                if let Some(cur) = stack.last_mut() {
                    let c = match r.resolve_char_ref().ok()? {
                        Some(c) => c,
                        None => match r.xml10_content().as_ref() {
                            "amp" => '&',
                            "lt" => '<',
                            "gt" => '>',
                            "quot" => '"',
                            "apos" => '\'',
                            _ => return None,
                        },
                    };
                    cur.text.push(c);
                }
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_element_namespaces_and_xsi_type() {
        let root = parse(
            r#"<a xmlns="urn:a" xmlns:b="urn:b" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
                 <b:c xsi:type="b:T" k="v">x &amp; y</b:c><d xsi:type="U"/></a>"#,
        )
        .unwrap();
        assert_eq!(root.ns, "urn:a");
        let c = root.first("urn:b", "c").unwrap();
        assert_eq!(c.text, "x & y");
        assert_eq!(c.attr("k"), Some("v"));
        assert_eq!(c.xsi_type, Some(("urn:b".into(), "T".into())));
        let d = root.first("urn:a", "d").unwrap();
        assert_eq!(d.xsi_type, Some(("urn:a".into(), "U".into())));
    }

    #[test]
    fn malformed_xml_is_none() {
        assert_eq!(parse("<a><b></a>").unwrap_err(), ParseError::Malformed);
    }

    #[test]
    fn deep_nesting_is_refused() {
        let deep = |n: usize| format!("{}{}", "<a>".repeat(n), "</a>".repeat(n));
        assert!(parse(&deep(MAX_DEPTH)).is_ok());
        assert_eq!(
            parse(&deep(MAX_DEPTH + 1)).unwrap_err(),
            ParseError::TooDeep
        );
        assert_eq!(parse(&deep(100_000)).unwrap_err(), ParseError::TooDeep);
    }
}
