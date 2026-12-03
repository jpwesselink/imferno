//! Text edits of the XML documents of a package (CPL, Packing List, Asset
//! Map), for recipe mutations: remove an element, replace its text, or
//! insert a fragment next to it. The builder writes these documents, so a
//! plain scan for the element's tags is enough: no namespace resolution,
//! an optional prefix is ignored.

/// Which document an edit applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doc {
    /// CPL number `n` of the package.
    Cpl(usize),
    Pkl,
    AssetMap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XmlOp {
    /// Remove the element (and the indentation of its line).
    Remove,
    /// Replace the content of the element.
    Text(String),
    /// Insert a fragment right after the element.
    InsertAfter(String),
    /// Insert a fragment right before the element.
    InsertBefore(String),
    /// Insert a copy of the element right after it.
    Duplicate,
}

/// One edit: the `occurrence`-th (from 0) element named `element`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlEdit {
    pub doc: Doc,
    pub element: String,
    pub occurrence: usize,
    pub op: XmlOp,
}

/// Start of the `n`-th start tag `<element` (any prefix).
fn find_open(xml: &str, element: &str, mut n: usize) -> Option<usize> {
    let b = xml.as_bytes();
    let mut i = 0;
    while let Some(off) = xml[i..].find('<') {
        let at = i + off;
        i = at + 1;
        if matches!(b.get(at + 1), Some(b'/' | b'?' | b'!')) {
            continue;
        }
        let name_end = at
            + 1
            + xml[at + 1..]
                .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
                .unwrap_or(xml.len() - at - 1);
        let qname = &xml[at + 1..name_end];
        let local = qname.rsplit(':').next().unwrap_or(qname);
        if local == element {
            if n == 0 {
                return Some(at);
            }
            n -= 1;
        }
    }
    None
}

/// The byte range of the element whose start tag begins at `at`.
fn element_range(xml: &str, at: usize, element: &str) -> Option<(usize, usize, usize, usize)> {
    let open_end = at + xml[at..].find('>')? + 1;
    if xml[..open_end].ends_with("/>") {
        return Some((at, open_end, open_end, open_end));
    }
    // Depth-aware search for the matching end tag of the same local name.
    let mut depth = 1;
    let mut i = open_end;
    while let Some(off) = xml[i..].find('<') {
        let t = i + off;
        let close = xml[t..].starts_with("</");
        let s = if close { t + 2 } else { t + 1 };
        let e = s + xml[s..].find(|c: char| c.is_whitespace() || c == '>' || c == '/')?;
        let q = &xml[s..e];
        let local = q.rsplit(':').next().unwrap_or(q);
        let tag_end = t + xml[t..].find('>')? + 1;
        if local == element {
            if close {
                depth -= 1;
                if depth == 0 {
                    return Some((at, open_end, t, tag_end));
                }
            } else if !xml[..tag_end].ends_with("/>") {
                depth += 1;
            }
        }
        i = tag_end;
    }
    None
}

/// `xml` with `op` applied to the `occurrence`-th `element`; `None` when
/// there is no such element.
pub fn apply(xml: &str, element: &str, occurrence: usize, op: &XmlOp) -> Option<String> {
    let at = find_open(xml, element, occurrence)?;
    let (start, content_start, content_end, end) = element_range(xml, at, element)?;
    let mut out = String::with_capacity(xml.len());
    match op {
        XmlOp::Remove => {
            let line_start = xml[..start].rfind('\n').map_or(0, |n| n + 1);
            let cut = if xml[line_start..start].trim().is_empty() && xml[end..].starts_with('\n') {
                (line_start, end + 1)
            } else {
                (start, end)
            };
            out.push_str(&xml[..cut.0]);
            out.push_str(&xml[cut.1..]);
        }
        XmlOp::Text(t) => {
            if content_start == end {
                // <X/> becomes <X>t</X>.
                let open = xml[start..end].trim_end_matches("/>").trim_end();
                out.push_str(&xml[..start]);
                out.push_str(open);
                out.push('>');
                out.push_str(t);
                let q = &xml[start + 1
                    ..start
                        + 1
                        + open[1..]
                            .find(char::is_whitespace)
                            .unwrap_or(open.len() - 1)];
                out.push_str(&format!("</{q}>"));
                out.push_str(&xml[end..]);
            } else {
                out.push_str(&xml[..content_start]);
                out.push_str(t);
                out.push_str(&xml[content_end..]);
            }
        }
        XmlOp::InsertAfter(f) => {
            out.push_str(&xml[..end]);
            out.push_str(f);
            out.push_str(&xml[end..]);
        }
        XmlOp::Duplicate => {
            let line_start = xml[..start].rfind('\n').map_or(0, |n| n + 1);
            let indent = &xml[line_start..start];
            out.push_str(&xml[..end]);
            if indent.trim().is_empty() {
                out.push('\n');
                out.push_str(indent);
            }
            out.push_str(&xml[start..end]);
            out.push_str(&xml[end..]);
        }
        XmlOp::InsertBefore(f) => {
            out.push_str(&xml[..start]);
            out.push_str(f);
            out.push_str(&xml[start..]);
        }
    }
    Some(out)
}

/// Apply every edit of `doc`; panics naming the edit when its element is
/// missing.
pub fn apply_all(xml: &str, doc: Doc, edits: &[XmlEdit]) -> String {
    let mut x = xml.to_string();
    for e in edits.iter().filter(|e| e.doc == doc) {
        x = apply(&x, &e.element, e.occurrence, &e.op)
            .unwrap_or_else(|| panic!("XML edit {e:?}: no such element in {doc:?}"));
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: &str =
        "<A>\n  <Id>1</Id>\n  <cc:B x=\"1\">\n    <Id>2</Id>\n  </cc:B>\n  <C/>\n</A>\n";

    #[test]
    fn edits() {
        assert_eq!(
            apply(X, "Id", 1, &XmlOp::Text("9".into())).unwrap(),
            X.replace("<Id>2</Id>", "<Id>9</Id>")
        );
        assert_eq!(
            apply(X, "B", 0, &XmlOp::Remove).unwrap(),
            "<A>\n  <Id>1</Id>\n  <C/>\n</A>\n"
        );
        assert_eq!(
            apply(X, "C", 0, &XmlOp::Text("t".into())).unwrap(),
            X.replace("<C/>", "<C>t</C>")
        );
        assert_eq!(
            apply(X, "Id", 0, &XmlOp::InsertAfter("<D/>".into())).unwrap(),
            X.replace("<Id>1</Id>", "<Id>1</Id><D/>")
        );
        assert!(apply(X, "Id", 2, &XmlOp::Remove).is_none());
        assert_eq!(
            apply(X, "C", 0, &XmlOp::Duplicate).unwrap(),
            X.replace("<C/>", "<C/>\n  <C/>")
        );
    }
}
