//! The form of the XML Signature elements of a package document: the
//! `Signer` and `Signature` children of its root element, as written.
//!
//! Only the structure is read (which elements are present, how many, which
//! algorithm URIs they name). Nothing is verified: no digest, signature or
//! certificate is computed or checked.

/// One `Reference` of `Signature/SignedInfo`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct ReferenceForm {
    /// The `URI` attribute, when present.
    pub uri: Option<String>,
    /// The `Algorithm` of each `DigestMethod` child.
    pub digest_methods: Vec<Option<String>>,
    /// The `Algorithm` of each `Transforms/Transform`.
    pub transforms: Vec<Option<String>>,
}

/// One `X509Data` element, with the number of its `X509IssuerSerial` and
/// `X509Certificate` children.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct X509DataForm {
    pub issuer_serials: usize,
    pub certificates: usize,
}

/// The Signer and Signature of a document.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct DsigForm {
    /// A `Signer` child of the root.
    pub signer: bool,
    /// A `Signature` child of the root.
    pub signature: bool,
    /// The `X509Data` children of `Signer`.
    pub signer_x509: Vec<X509DataForm>,
    /// A `Signature/KeyInfo` element.
    pub key_info: bool,
    /// The `X509Data` children of `Signature/KeyInfo`.
    pub key_info_x509: Vec<X509DataForm>,
    /// A `Signature/Object` element.
    pub object: bool,
    /// The `Algorithm` of each `SignedInfo/CanonicalizationMethod`.
    pub canonicalization: Vec<Option<String>>,
    /// The `Algorithm` of each `SignedInfo/SignatureMethod`.
    pub signature_method: Vec<Option<String>>,
    /// The `SignedInfo/Reference` elements.
    pub references: Vec<ReferenceForm>,
    /// Elements nest deeper than [`MAX_DEPTH`]: reading stopped there, so
    /// the form is incomplete and was not validated.
    pub too_deep: bool,
}

impl DsigForm {
    /// Whether X.509 certificates are used: an `X509Data` in the Signer or
    /// in the Signature's KeyInfo.
    pub fn uses_x509(&self) -> bool {
        !self.signer_x509.is_empty() || !self.key_info_x509.is_empty()
    }

    /// The Signer holds one `X509Data` with one `X509IssuerSerial`.
    pub fn signer_has_one_issuer_serial(&self) -> bool {
        matches!(self.signer_x509.as_slice(), [x] if x.issuer_serials == 1)
    }
}

/// Read the form of the Signer and Signature children of the root element
/// of `xml`, by local name (any prefix). Reading stops at the first XML
/// error, or where elements nest deeper than [`MAX_DEPTH`]
/// ([`DsigForm::too_deep`]); what was read up to there is returned.
pub(crate) fn read(xml: &str) -> DsigForm {
    use quick_xml::events::{BytesStart, Event};

    fn attr(e: &BytesStart<'_>, name: &str) -> Option<String> {
        e.attributes()
            .flatten()
            .find(|a| a.key.local_name().as_ref() == name)
            .and_then(|a| {
                a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                    .ok()
                    .map(|v| v.trim().to_string())
            })
    }

    let mut form = DsigForm::default();
    let mut reader = quick_xml::Reader::from_str(xml);
    // The open elements down to [`MATCHED_DEPTH`]; `depth` counts them all.
    let mut path: Vec<String> = Vec::new();
    let mut depth = 0usize;
    loop {
        let (e, opens) = match reader.read_event() {
            Ok(Event::Start(e)) => (e, true),
            Ok(Event::Empty(e)) => (e, false),
            Ok(Event::End(_)) => {
                depth = depth.saturating_sub(1);
                path.truncate(depth.min(MATCHED_DEPTH));
                continue;
            }
            Ok(Event::Eof) | Err(_) => return form,
            Ok(_) => continue,
        };
        if opens {
            if depth >= MAX_DEPTH {
                form.too_deep = true;
                return form;
            }
            depth += 1;
        }
        // Only elements at most MATCHED_DEPTH levels deep are read.
        let level = if opens { depth } else { depth + 1 };
        if level > MATCHED_DEPTH {
            continue;
        }
        let local = e.local_name().as_ref().to_string();
        // The path below the root, with this element last.
        let below: Vec<&str> = path
            .iter()
            .skip(1)
            .map(String::as_str)
            .chain([local.as_str()])
            .collect();
        if !path.is_empty() {
            match below.as_slice() {
                ["Signer"] => form.signer = true,
                ["Signature"] => form.signature = true,
                ["Signer", "X509Data"] => form.signer_x509.push(X509DataForm::default()),
                ["Signer", "X509Data", "X509IssuerSerial"] => {
                    if let Some(x) = form.signer_x509.last_mut() {
                        x.issuer_serials += 1;
                    }
                }
                ["Signature", "KeyInfo"] => form.key_info = true,
                ["Signature", "KeyInfo", "X509Data"] => {
                    form.key_info_x509.push(X509DataForm::default())
                }
                ["Signature", "KeyInfo", "X509Data", "X509IssuerSerial"] => {
                    if let Some(x) = form.key_info_x509.last_mut() {
                        x.issuer_serials += 1;
                    }
                }
                ["Signature", "KeyInfo", "X509Data", "X509Certificate"] => {
                    if let Some(x) = form.key_info_x509.last_mut() {
                        x.certificates += 1;
                    }
                }
                ["Signature", "Object"] => form.object = true,
                ["Signature", "SignedInfo", "CanonicalizationMethod"] => {
                    form.canonicalization.push(attr(&e, "Algorithm"))
                }
                ["Signature", "SignedInfo", "SignatureMethod"] => {
                    form.signature_method.push(attr(&e, "Algorithm"))
                }
                ["Signature", "SignedInfo", "Reference"] => form.references.push(ReferenceForm {
                    uri: attr(&e, "URI"),
                    ..Default::default()
                }),
                ["Signature", "SignedInfo", "Reference", "DigestMethod"] => {
                    if let Some(r) = form.references.last_mut() {
                        r.digest_methods.push(attr(&e, "Algorithm"));
                    }
                }
                ["Signature", "SignedInfo", "Reference", "Transforms", "Transform"] => {
                    if let Some(r) = form.references.last_mut() {
                        r.transforms.push(attr(&e, "Algorithm"));
                    }
                }
                _ => {}
            }
        }
        if opens {
            path.push(local);
        }
    }
}

/// The deepest element the reader matches: the root plus the five levels
/// of `Signature/SignedInfo/Reference/Transforms/Transform`.
const MATCHED_DEPTH: usize = 6;

/// The deepest nesting read; a deeper document is not read further
/// ([`DsigForm::too_deep`]).
pub(crate) const MAX_DEPTH: usize = 256;

#[cfg(test)]
mod tests {
    use super::*;

    const SIGNED: &str = r##"<PackingList xmlns="urn:pkl" xmlns:ds="http://www.w3.org/2000/09/xmldsig#">
        <Id>x</Id>
        <Signer><ds:X509Data><ds:X509IssuerSerial><ds:X509IssuerName>CN=a</ds:X509IssuerName><ds:X509SerialNumber>1</ds:X509SerialNumber></ds:X509IssuerSerial></ds:X509Data></Signer>
        <ds:Signature>
          <ds:SignedInfo>
            <ds:CanonicalizationMethod Algorithm="http://www.w3.org/TR/2001/REC-xml-c14n-20010315"/>
            <ds:SignatureMethod Algorithm="http://www.w3.org/2001/04/xmldsig-more#rsa-sha256"/>
            <ds:Reference URI="">
              <ds:Transforms><ds:Transform Algorithm="http://www.w3.org/2000/09/xmldsig#enveloped-signature"/></ds:Transforms>
              <ds:DigestMethod Algorithm="http://www.w3.org/2000/09/xmldsig#sha1"/>
              <ds:DigestValue>AA==</ds:DigestValue>
            </ds:Reference>
          </ds:SignedInfo>
          <ds:SignatureValue>AA==</ds:SignatureValue>
          <ds:KeyInfo>
            <ds:X509Data><ds:X509IssuerSerial/><ds:X509Certificate>AA==</ds:X509Certificate></ds:X509Data>
            <ds:X509Data><ds:X509IssuerSerial/><ds:X509Certificate>AA==</ds:X509Certificate></ds:X509Data>
          </ds:KeyInfo>
        </ds:Signature>
    </PackingList>"##;

    #[test]
    fn reads_the_form_of_a_signed_document() {
        let f = read(SIGNED);
        assert!(f.signer && f.signature && f.key_info && !f.object);
        assert!(f.uses_x509() && f.signer_has_one_issuer_serial());
        assert_eq!(f.key_info_x509.len(), 2);
        assert!(f
            .key_info_x509
            .iter()
            .all(|x| x.issuer_serials == 1 && x.certificates == 1));
        assert_eq!(
            f.canonicalization,
            [Some(
                "http://www.w3.org/TR/2001/REC-xml-c14n-20010315".to_string()
            )]
        );
        assert_eq!(f.references.len(), 1);
        let r = &f.references[0];
        assert_eq!(r.uri.as_deref(), Some(""));
        assert_eq!(r.digest_methods.len(), 1);
        assert_eq!(r.transforms.len(), 1);
    }

    #[test]
    fn only_root_children_count() {
        let xml = r#"<Root><Ext><Signer/><Signature/></Ext></Root>"#;
        let f = read(xml);
        assert!(!f.signer && !f.signature);
        assert_eq!(read("<Root/>"), DsigForm::default());
    }

    #[test]
    fn deep_nesting_stops_reading_quickly() {
        let n = 200_000;
        let xml = format!(
            "<Root xmlns:x=\"urn:x\"><Signer>{}</Signer><Signature/></Root>",
            "<x:a>".repeat(n)
        );
        let start = std::time::Instant::now();
        let f = read(&xml);
        assert!(f.too_deep && f.signer && !f.signature);
        assert!(start.elapsed() < std::time::Duration::from_secs(2));

        // Nesting up to the limit is read to the end.
        let ok = format!(
            "<Root><Signer>{}{}</Signer><Signature/></Root>",
            "<a>".repeat(MAX_DEPTH - 2),
            "</a>".repeat(MAX_DEPTH - 2)
        );
        let f = read(&ok);
        assert!(!f.too_deep && f.signer && f.signature);
    }
}
