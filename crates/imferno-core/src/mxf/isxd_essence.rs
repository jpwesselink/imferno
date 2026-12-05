//! ST 2067-202 rules on the essence of an ISXD Track File: the keys of the
//! frame-wrapped data elements and the XML documents they hold.
//!
//! - **§8.1** (with §7.1 and §7.4) — each element in the essence has the
//!   Frame Wrapped ISXD Data key.
//! - **§7.4** — each Data Item holds a single Data Element (the element
//!   count byte of the key is not above 1).
//! - **§5.3**, **§8.3** — each value is a well-formed XML document; all
//!   documents have the same root element name and namespace; the default
//!   namespace in scope on the root is the NamespaceURI of the
//!   ISXDDataEssenceDescriptor.
//!
//! Only the essence partitions are read, packet by packet, each value at
//! most [`MAX_DOCUMENT_BYTES`]. Native-only.

use std::io::{Read, Seek};
use std::path::Path;

use crate::catalogue::st2067_202::{self, St2067_202Edition};
use crate::diagnostics::rule::Rule;
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::audio_mca::{extract_all_fields, extract_field};
use crate::mxf::iab_track_file::hex_ul;
use crate::mxf::isxd::is_isxd;
use crate::mxf::partitions::{essence_klvs, is_fill_key, klv_value};

/// Most bytes of one ISXD document read.
const MAX_DOCUMENT_BYTES: u64 = 64 * 1024 * 1024;

/// Whether `key` is the Frame Wrapped ISXD Data key of §8.1 Table 2,
/// `060e2b34.01020105.0e090502.01kk01nn`, ignoring the version byte.
fn is_isxd_key(key: &[u8; 16]) -> bool {
    key[..7] == [0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01]
        && key[8..13] == [0x0e, 0x09, 0x05, 0x02, 0x01]
        && key[14] == 0x01
}

/// The root element of a document: whether it has a prefix, its local
/// name, its namespace (empty when it has none) and the default namespace
/// in scope on it (empty when there is none).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Root {
    prefixed: bool,
    local: String,
    namespace: String,
    default_namespace: String,
}

/// The root of `doc` when it is a well-formed XML document.
fn read_root(doc: &[u8]) -> Option<Root> {
    use quick_xml::events::Event;
    use quick_xml::name::{QName, ResolveResult};

    let text = std::str::from_utf8(doc).ok()?;
    let mut reader = quick_xml::NsReader::from_str(text);
    let mut root: Option<Root> = None;
    let mut depth = 0usize;
    loop {
        let event = reader.read_event().ok()?;
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                if depth == 0 {
                    if root.is_some() {
                        return None;
                    }
                    let resolver = reader.resolver();
                    // An unprefixed name resolves to the default namespace.
                    let default_namespace = match resolver.resolve_element(QName("x")).0 {
                        ResolveResult::Bound(n) => n.as_ref().to_string(),
                        _ => String::new(),
                    };
                    root = Some(Root {
                        default_namespace,
                        prefixed: e.name().prefix().is_some(),
                        local: e.local_name().as_ref().to_string(),
                        namespace: match resolver.resolve_element(e.name()).0 {
                            ResolveResult::Bound(n) => n.as_ref().to_string(),
                            ResolveResult::Unbound => String::new(),
                            ResolveResult::Unknown(_) => return None,
                        },
                    });
                }
                if matches!(event, Event::Start(_)) {
                    depth += 1;
                }
            }
            Event::End(_) => depth = depth.checked_sub(1)?,
            Event::Text(ref t) if depth == 0 => {
                if !t.trim().is_empty() {
                    return None;
                }
            }
            Event::Eof => return (depth == 0).then_some(root).flatten(),
            _ => {}
        }
    }
}

/// What the documents of the stream show, collected one element at a
/// time.
#[derive(Default)]
struct Stream {
    elements: usize,
    other_keys: Vec<String>,
    not_single: usize,
    not_xml: Vec<usize>,
    first_root: Option<(usize, Root)>,
    other_root: Option<(usize, Root)>,
    namespace_off: Vec<(usize, Root)>,
    /// The first element with another key, and the first keyed as one of
    /// several.
    first_other: Option<usize>,
    first_not_single: Option<usize>,
    /// The byte offset of each element's key, when known.
    offsets: Vec<u64>,
}

impl Stream {
    fn add(&mut self, key: &[u8; 16], value: Option<&[u8]>, namespace_uri: Option<&str>) {
        let i = self.elements;
        if !self.add_key(Some(key)) {
            return;
        }
        let Some(root) = value.and_then(read_root) else {
            self.not_xml.push(i);
            return;
        };
        match &self.first_root {
            None => self.first_root = Some((i, root.clone())),
            Some((_, first)) => {
                if self.other_root.is_none()
                    && (first.local != root.local || first.namespace != root.namespace)
                {
                    self.other_root = Some((i, root.clone()));
                }
            }
        }
        if let Some(ns) = namespace_uri {
            // §5.3: the root's namespace; §8.3: the default namespace.
            if root.namespace != ns || root.default_namespace != ns {
                self.namespace_off.push((i, root));
            }
        }
    }

    /// The key checks of one element, `None` when its key is not known;
    /// whether it is an ISXD data element. Its document is not read: for
    /// an encrypted triplet, whose value is not the document.
    fn add_key(&mut self, key: Option<&[u8; 16]>) -> bool {
        let i = self.elements;
        self.elements += 1;
        let Some(key) = key else {
            return false;
        };
        if !is_isxd_key(key) {
            self.first_other.get_or_insert(i);
            self.other_keys.push(hex_ul(key));
            return false;
        }
        // Byte 14 is the element count. A count of 0 is left alone: it
        // does not say the item holds more than one element.
        if key[13] > 0x01 {
            self.first_not_single.get_or_insert(i);
            self.not_single += 1;
        }
        true
    }

    fn issues(self, namespace_uri: Option<&str>, path: &Path) -> Vec<ValidationIssue> {
        let ed = St2067_202Edition::V2023;
        let file = path.display();
        let mut out = Vec::new();
        let mut push = |at: Location,
                        rule: &'static Rule<St2067_202Edition>,
                        message: String,
                        detail: String| {
            out.push(
                ValidationIssue::from_rule(rule, ed, message)
                    .with_detail(detail)
                    .with_location(at),
            );
        };
        // The element `i` (from 0).
        let element = |i: Option<usize>| {
            let mut loc = Location::new().with_file(path.to_path_buf());
            loc.offset = i.and_then(|i| self.offsets.get(i).copied());
            loc
        };
        let first = |v: &[usize]| {
            v.iter()
                .take(5)
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        };
        if !self.other_keys.is_empty() {
            push(
                element(self.first_other),
                &st2067_202::DataElementKeyInvalid,
                format!(
                    "{} of the {} elements in this ISXD track file's essence are not ISXD data elements.",
                    self.other_keys.len(),
                    self.elements
                ),
                format!(
                    "MXF {file}: essence keys {} are not the Frame Wrapped ISXD Data key \
                     060e2b34.01020105.0e090502.01kk01nn (ST 2067-202 §8.1 Table 2; only Data \
                     Elements, §7.4).",
                    self.other_keys[..self.other_keys.len().min(3)].join(", ")
                ),
            );
        }
        if self.not_single > 0 {
            push(
                element(self.first_not_single),
                &st2067_202::DataItemNotSingleElement,
                format!(
                    "{} ISXD data elements of this track file are keyed as one of several in their item.",
                    self.not_single
                ),
                format!(
                    "MXF {file}: {} ISXD data key(s) with an element count (byte 14) above 1; \
                     ST 2067-202 §7.4: each Data Item contains only a single Data Element.",
                    self.not_single
                ),
            );
        }
        if !self.not_xml.is_empty() {
            push(
                element(self.not_xml.first().copied()),
                &st2067_202::DocumentNotXml,
                format!(
                    "{} frames of this ISXD track file do not hold a well-formed XML document.",
                    self.not_xml.len()
                ),
                format!(
                    "MXF {file}: the ISXD elements at positions {} (from 0) are not well-formed \
                     XML 1.0 documents in UTF-8, or are larger than 64 MiB; ST 2067-202 §5.3, \
                     §8.3: each frame-wrapped data item contains a Constrained XML Document.",
                    first(&self.not_xml)
                ),
            );
        }
        if let (Some((_, a)), Some((j, b))) = (&self.first_root, &self.other_root) {
            push(
                element(Some(*j)),
                &st2067_202::DocumentRootNotIdentical,
                "The XML documents of this ISXD track file do not all have the same root element."
                    .into(),
                format!(
                    "MXF {file}: the first document's root is {{{}}}{}, document {j}'s is \
                     {{{}}}{}; ST 2067-202 §5.3 requires identical root element name and \
                     namespace name.",
                    a.namespace, a.local, b.namespace, b.local
                ),
            );
        }
        if let (Some(ns), Some((i, root))) = (namespace_uri, self.namespace_off.first()) {
            let n = self.namespace_off.len();
            let prefixed = self
                .namespace_off
                .iter()
                .all(|(_, r)| r.prefixed && r.namespace == ns && r.default_namespace.is_empty());
            // When no document is in that namespace (not only written with a
            // prefix), the descriptor is what differs; else the first
            // document that is not.
            let at = if n == self.elements && !prefixed {
                Location::mxf_set(path, "ISXDDataEssenceDescriptor")
            } else {
                element(Some(*i))
            };
            push(
                at,
                &st2067_202::DocumentNamespaceMismatch,
                if prefixed {
                    format!(
                        "{n} documents put a prefix on the root element; ST 2067-202 §8.3 asks for the descriptor's namespace as the default namespace (xmlns)."
                    )
                } else {
                    format!(
                        "{n} XML documents of this ISXD track file are not in the default namespace its descriptor names."
                    )
                },
                format!(
                    "MXF {file}: document {i} has root {}{{{}}}{} with {}; the NamespaceURI of \
                     the ISXDDataEssenceDescriptor is {ns}. ST 2067-202 §5.3: the root element \
                     is in that namespace; §8.3: the document is encoded with a default \
                     namespace equal to NamespaceURI.",
                    if root.prefixed { "prefixed " } else { "" },
                    root.namespace,
                    root.local,
                    if root.default_namespace.is_empty() {
                        "no default namespace".to_string()
                    } else {
                        format!("default namespace {}", root.default_namespace)
                    }
                ),
            );
        }
        out
    }
}

/// The NamespaceURI of the ISXDDataEssenceDescriptor in `regxml`.
fn namespace_uri(regxml: &str) -> Option<String> {
    extract_all_fields(regxml, "ISXDDataEssenceDescriptor")
        .iter()
        .find_map(|d| extract_field(d, "NamespaceURI"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Apply the essence rules to the ISXD Track File `r` reads. Nothing is
/// reported for a file without an ISXDDataEssenceDescriptor, or when the
/// essence partitions cannot be read.
pub fn check_isxd_essence<R: Read + Seek>(
    r: &mut R,
    regxml: &str,
    path: &Path,
) -> Vec<ValidationIssue> {
    if !is_isxd(regxml) {
        return Vec::new();
    }
    let Some(klvs) = essence_klvs(r) else {
        return Vec::new();
    };
    let ns = namespace_uri(regxml);
    let mut stream = Stream::default();
    for k in klvs.iter().filter(|k| !is_fill_key(&k.key)) {
        stream.offsets.push(k.value_at.saturating_sub(k.kl));
        // An encrypted triplet (ST 429-6) is the element its Source Key
        // names (not checked when that cannot be read); its value is
        // encrypted, so its document is not read.
        if k.is_encrypted() {
            stream.add_key(k.element_key());
            continue;
        }
        let value = if is_isxd_key(&k.key) {
            klv_value(r, k, MAX_DOCUMENT_BYTES)
        } else {
            None
        };
        stream.add(&k.key, value.as_deref(), ns.as_deref());
    }
    stream.issues(ns.as_deref(), path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: [u8; 16] = [
        0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x05, 0x0e, 0x09, 0x05, 0x02, 0x01, 0x01, 0x01,
        0x01,
    ];

    fn names(docs: &[(&[u8; 16], &str)], ns: Option<&str>) -> Vec<String> {
        let mut s = Stream::default();
        for (k, d) in docs {
            s.add(k, Some(d.as_bytes()), ns);
        }
        s.issues(ns, Path::new("/isxd.mxf"))
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    const DOC: &str =
        r#"<?xml version="1.0" encoding="UTF-8"?><Frame xmlns="urn:a"><v>1</v></Frame>"#;

    #[test]
    fn documents_in_the_descriptor_namespace_pass() {
        assert!(names(&[(&KEY, DOC), (&KEY, DOC)], Some("urn:a")).is_empty());
    }

    #[test]
    fn documents_are_well_formed_xml() {
        for bad in ["", "<Frame xmlns=\"urn:a\">", "<a/><b/>", "text"] {
            assert_eq!(
                names(&[(&KEY, bad)], Some("urn:a")),
                ["ST2067-202:2023:5.3/DocumentNotXml"],
                "{bad:?}"
            );
        }
    }

    #[test]
    fn roots_and_namespace_are_compared() {
        let other = r#"<Header xmlns="urn:a"/>"#;
        assert_eq!(
            names(&[(&KEY, DOC), (&KEY, other)], Some("urn:a")),
            ["ST2067-202:2023:5.3/DocumentRootNotIdentical"]
        );
        // A prefixed root without a default namespace.
        let prefixed = r#"<m:Frame xmlns:m="urn:a"/>"#;
        assert_eq!(
            names(&[(&KEY, prefixed)], Some("urn:a")),
            ["ST2067-202:2023:8.3/DocumentNamespaceMismatch"]
        );
        let mut s = Stream::default();
        s.add(&KEY, Some(prefixed.as_bytes()), Some("urn:a"));
        let found = s.issues(Some("urn:a"), Path::new("/isxd.mxf"));
        assert!(found[0]
            .message
            .contains("put a prefix on the root element"));
        // A prefixed root with the default namespace NamespaceURI.
        let both = r#"<m:Frame xmlns:m="urn:a" xmlns="urn:a"><v/></m:Frame>"#;
        assert!(names(&[(&KEY, both)], Some("urn:a")).is_empty());
        // An unprefixed root in the right default namespace.
        assert!(names(&[(&KEY, DOC)], Some("urn:a")).is_empty());
        assert_eq!(
            names(&[(&KEY, DOC)], Some("urn:b")),
            ["ST2067-202:2023:8.3/DocumentNamespaceMismatch"]
        );
        // Without a NamespaceURI (reported elsewhere) nothing is compared.
        assert!(names(&[(&KEY, DOC)], None).is_empty());
    }

    /// ST 429-6: an encrypted triplet is checked as the element its
    /// Source Key names; its encrypted value is not read as a document.
    #[test]
    fn encrypted_triplets_are_the_elements_their_source_keys_name() {
        let codes = |s: Stream| -> Vec<String> {
            s.issues(Some("urn:a"), Path::new("/isxd.mxf"))
                .into_iter()
                .map(|i| i.code)
                .collect()
        };
        let mut s = Stream::default();
        assert!(s.add_key(Some(&KEY)));
        assert!(!s.add_key(None));
        assert!(codes(s).is_empty());
        let mut pcm = KEY;
        pcm[8..16].copy_from_slice(&[0x0d, 0x01, 0x03, 0x01, 0x16, 0x01, 0x01, 0x01]);
        let mut two = KEY;
        two[13] = 0x02;
        let mut s = Stream::default();
        s.add_key(Some(&pcm));
        s.add_key(Some(&two));
        assert_eq!(
            codes(s),
            [
                "ST2067-202:2023:8.1/DataElementKeyInvalid",
                "ST2067-202:2023:7.4/DataItemNotSingleElement"
            ]
        );
    }

    #[test]
    fn keys_are_checked() {
        let mut pcm = KEY;
        pcm[8..16].copy_from_slice(&[0x0d, 0x01, 0x03, 0x01, 0x16, 0x01, 0x01, 0x01]);
        let mut two = KEY;
        two[13] = 0x02;
        assert_eq!(
            names(&[(&pcm, DOC), (&two, DOC)], Some("urn:a")),
            [
                "ST2067-202:2023:8.1/DataElementKeyInvalid",
                "ST2067-202:2023:7.4/DataItemNotSingleElement"
            ]
        );
        // An element count of 0 does not say there is more than one element.
        let mut zero = KEY;
        zero[13] = 0x00;
        assert!(names(&[(&zero, DOC)], Some("urn:a")).is_empty());
    }
}
