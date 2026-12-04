//! A small namespace-aware element tree of an OPL document: enough to read
//! the macros, their `xsi:type` and the QNames in it.

use std::collections::HashMap;
use std::rc::Rc;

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
    /// Where it is in the document (see [`Element::path`]).
    step: Option<Rc<Step>>,
}

/// One step of an element path: the local name, which child of that name
/// of its parent it is (from 1), and the parent's step. Shared, so that a
/// path costs one step per element however deep it is.
#[derive(Debug)]
struct Step {
    parent: Option<Rc<Step>>,
    name: String,
    n: usize,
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

    /// Its element path in the document, as findings name it: local names,
    /// `Name[n]` for the n-th child of that name after the first
    /// (`OutputProfileList/MacroList/Macro[2]/Name`).
    pub fn path(&self) -> String {
        let mut steps = Vec::new();
        let mut at = self.step.as_deref();
        while let Some(s) = at {
            steps.push(if s.n == 1 {
                s.name.clone()
            } else {
                format!("{}[{}]", s.name, s.n)
            });
            at = s.parent.as_deref();
        }
        steps.reverse();
        steps.join("/")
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

/// Set the place of `el`: a child of `parent`, of whose children `seen`
/// counts those read so far by name, or the root.
fn place(el: &mut Element, parent: Option<(&Element, &mut HashMap<String, usize>)>) {
    let (parent, n) = match parent {
        None => (None, 1),
        Some((p, seen)) => {
            let n = seen.entry(el.name.clone()).or_insert(0);
            *n += 1;
            (p.step.clone(), *n)
        }
    };
    el.step = Some(Rc::new(Step {
        parent,
        name: el.name.clone(),
        n,
    }));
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
    // Per open element, its children read so far by name.
    let mut seen: Vec<HashMap<String, usize>> = Vec::new();
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) => {
                if stack.len() >= MAX_DEPTH {
                    *too_deep = true;
                    return None;
                }
                let mut el = open(&e, &mut scopes)?;
                place(&mut el, stack.last().zip(seen.last_mut()));
                stack.push(el);
                seen.push(HashMap::new());
            }
            Event::Empty(e) => {
                let mut el = open(&e, &mut scopes)?;
                place(&mut el, stack.last().zip(seen.last_mut()));
                scopes.pop();
                match stack.last_mut() {
                    Some(parent) => parent.children.push(el),
                    None => return Some(el),
                }
            }
            Event::End(_) => {
                scopes.pop();
                seen.pop();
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
    fn element_paths_count_siblings_of_one_name() {
        let root = parse("<a><b/><c><d/></c><b><d/><d/></b></a>").unwrap();
        let paths: Vec<String> = root.children.iter().map(|c| c.path()).collect();
        assert_eq!(paths, ["a/b", "a/c", "a/b[2]"]);
        assert_eq!(root.children[2].children[1].path(), "a/b[2]/d[2]");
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
