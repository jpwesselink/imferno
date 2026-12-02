//! Verification of the enveloped XML signature of a package document
//! (W3C XML Signature Syntax and Processing, core validation §3.2):
//!
//! 1. Reference validation: the digest of the document without its
//!    `Signature` (Reference `URI=""` with the enveloped-signature
//!    transform, then Canonical XML 1.0) equals the `DigestValue`.
//! 2. Signature validation: the `SignatureValue` is the RSA PKCS#1 v1.5
//!    signature of the canonical `SignedInfo`, made with the key of the
//!    signer's certificate.
//!
//! and the certificates of `KeyInfo`, as far as the files show them: each
//! `X509IssuerSerial` names the certificate of its `X509Data`, the
//! `Signer` names the certificate that signed, and the certificates make
//! up the chain from that certificate to a self-signed root, each signed
//! by the next. Whether that root is trusted, whether a certificate was
//! revoked or valid at signing time, and the ST 430-2 certificate profile
//! are not checked.
//!
//! Supported: canonicalization C14N 1.0 (with or without comments),
//! digests SHA-1 and SHA-256, signature methods RSA-SHA256 and RSA-SHA1
//! (and RSA with SHA-1, SHA-256, SHA-384 and SHA-512 for the certificates).
//! Anything else is reported as [`Finding::NotVerified`], never as an
//! invalid signature.

use super::c14n::{self, C14nError};
use super::x509::{self, Cert, Hash};
use super::DsigForm;
use base64::Engine;

pub(crate) const C14N: &str = "http://www.w3.org/TR/2001/REC-xml-c14n-20010315";
const C14N_COMMENTS: &str = "http://www.w3.org/TR/2001/REC-xml-c14n-20010315#WithComments";
pub(crate) const ENVELOPED: &str = "http://www.w3.org/2000/09/xmldsig#enveloped-signature";
pub(crate) const SHA1: &str = "http://www.w3.org/2000/09/xmldsig#sha1";
pub(crate) const SHA256: &str = "http://www.w3.org/2001/04/xmlenc#sha256";
pub(crate) const RSA_SHA256: &str = "http://www.w3.org/2001/04/xmldsig-more#rsa-sha256";
pub(crate) const RSA_SHA1: &str = "http://www.w3.org/2000/09/xmldsig#rsa-sha1";

/// The most certificates of a `KeyInfo` that are read.
const MAX_CERTIFICATES: usize = 32;

/// What verification found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Finding {
    /// The digest of the document differs from the `DigestValue`: the
    /// document changed after it was signed.
    DigestMismatch(String),
    /// The `SignatureValue` does not verify with the key of the signer's
    /// certificate (or of any certificate of `KeyInfo`).
    SignatureValueInvalid(String),
    /// The `Signer` does not name the certificate that signed.
    SignerNotSigningCertificate(String),
    /// `KeyInfo` does not hold the entire chain of the signer's
    /// certificate.
    ChainIncomplete(String),
    /// An `X509IssuerSerial` does not name the certificate of its
    /// `X509Data`.
    IssuerSerialMismatch(String),
    /// An `X509IssuerName` is not an RFC 2253 name.
    IssuerNameNotRfc2253(String),
    /// Part of the signature could not be verified; the text says what
    /// and why.
    NotVerified(String),
}

fn b64(text: &str) -> Option<Vec<u8>> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    base64::engine::general_purpose::STANDARD
        .decode(compact)
        .ok()
}

/// Verify the signature of the document `xml`, whose form is `form`.
/// Nothing for a document without a `Signature` or one whose form could
/// not be read to the end (reported elsewhere).
pub(crate) fn verify(xml: &str, form: &DsigForm) -> Vec<Finding> {
    let mut out = Vec::new();
    if !form.signature || form.too_deep {
        return out;
    }
    if form.signatures > 1 {
        out.push(Finding::NotVerified(format!(
            "the root element has {} Signature elements",
            form.signatures
        )));
        return out;
    }

    // The certificates of KeyInfo, and whether each X509IssuerSerial
    // names the certificate next to it.
    if form.key_info_x509.len() > MAX_CERTIFICATES {
        out.push(Finding::NotVerified(format!(
            "KeyInfo holds {} X509Data elements; imferno reads at most {MAX_CERTIFICATES}",
            form.key_info_x509.len()
        )));
        return out;
    }
    let mut certs: Vec<(usize, Cert)> = Vec::new();
    for (i, x) in form.key_info_x509.iter().enumerate() {
        let n = i + 1;
        let Some(text) = &x.certificate else { continue };
        let cert = match Cert::from_base64(text) {
            Ok(c) => c,
            Err(e) => {
                out.push(Finding::NotVerified(format!(
                    "the X509Certificate of X509Data {n} could not be read: {e}"
                )));
                continue;
            }
        };
        if let (Some(name), Some(serial)) = (&x.issuer_name, &x.serial_number) {
            if let Some(problem) = issuer_serial_problem(name, serial, &cert, &mut out) {
                out.push(Finding::IssuerSerialMismatch(format!(
                    "X509Data {n} ({}): {problem}",
                    cert.subject_text()
                )));
            }
        }
        certs.push((n, cert));
    }
    // The Signer's X509IssuerSerial and the certificate it names.
    let signer_ref = match form.signer_x509.as_slice() {
        [x] => x.issuer_name.as_ref().zip(x.serial_number.as_ref()),
        _ => None,
    };
    let mut named: Option<usize> = None;
    if let Some((name, serial)) = signer_ref {
        let parsed = x509::parse_rfc2253(name);
        if let Err(e) = &parsed {
            out.push(Finding::IssuerNameNotRfc2253(format!(
                "Signer X509IssuerName '{name}': {e}"
            )));
        }
        let serial_ok = |c: &Cert| x509::canonical_serial(serial).as_deref() == Some(&c.serial());
        named = certs.iter().position(|(_, c)| {
            serial_ok(c)
                && match &parsed {
                    Ok(dn) => x509::dn_matches(dn, c.issuer()).unwrap_or(true),
                    Err(_) => true,
                }
        });
        if named.is_none() {
            out.push(Finding::SignerNotSigningCertificate(format!(
                "the Signer names the certificate with serial number {} issued by '{name}', \
                 which KeyInfo does not carry",
                serial.trim()
            )));
        }
    }

    // Algorithms.
    let mut supported = true;
    let mut unsupported = |what: String| {
        out.push(Finding::NotVerified(what));
        supported = false;
    };
    let with_comments = match form.canonicalization.as_slice() {
        [Some(a)] if a == C14N => false,
        [Some(a)] if a == C14N_COMMENTS => true,
        other => {
            unsupported(format!(
                "the CanonicalizationMethod {} is not one imferno supports",
                algos(other)
            ));
            false
        }
    };
    let sig_hash = match form.signature_method.as_slice() {
        [Some(a)] if a == RSA_SHA256 => Some(Hash::Sha256),
        [Some(a)] if a == RSA_SHA1 => Some(Hash::Sha1),
        other => {
            unsupported(format!(
                "the SignatureMethod {} is not one imferno supports",
                algos(other)
            ));
            None
        }
    };
    let reference = match form.references.as_slice() {
        [r] => Some(r),
        refs => {
            unsupported(format!(
                "SignedInfo has {} Reference elements; imferno verifies one",
                refs.len()
            ));
            None
        }
    };
    let mut digest_hash = None;
    if let Some(r) = reference {
        if r.uri.as_deref() != Some("") {
            unsupported("the Reference does not have URI=\"\"".into());
        }
        let transforms_ok = match r.transforms.as_slice() {
            [Some(t)] => t == ENVELOPED,
            [Some(t), Some(c)] => t == ENVELOPED && c == C14N,
            _ => false,
        };
        if !transforms_ok {
            unsupported(format!(
                "the Reference transforms {} are not the enveloped-signature transform",
                algos(&r.transforms)
            ));
        }
        digest_hash = match r.digest_methods.as_slice() {
            [Some(a)] if a == SHA1 => Some(Hash::Sha1),
            [Some(a)] if a == SHA256 => Some(Hash::Sha256),
            other => {
                unsupported(format!(
                    "the DigestMethod {} is not one imferno supports",
                    algos(other)
                ));
                None
            }
        };
    }
    if !supported {
        return out;
    }
    let (Some(reference), Some(digest_hash), Some(sig_hash)) = (reference, digest_hash, sig_hash)
    else {
        return out;
    };

    // 1. Reference validation.
    match c14n::document_without_signature(xml) {
        Ok(canonical) => {
            let actual = digest_hash.digest(&canonical);
            let expected = reference.digest_value.as_deref().and_then(b64);
            if expected.as_deref() != Some(actual.as_slice()) {
                let b = base64::engine::general_purpose::STANDARD.encode(&actual);
                out.push(Finding::DigestMismatch(format!(
                    "DigestValue {}; the document digests to {b}",
                    reference.digest_value.as_deref().unwrap_or("(none)")
                )));
            }
        }
        Err(e) => {
            // The SignedInfo is read from the same text: it would fail
            // the same way.
            out.push(not_canonical("document", &e));
            return out;
        }
    }

    // 2. Signature validation.
    let signed_info = match c14n::signed_info(xml, with_comments) {
        Ok(s) => s,
        Err(e) => {
            out.push(not_canonical("SignedInfo", &e));
            return out;
        }
    };
    let Some(sig) = form.signature_value.as_deref().and_then(b64) else {
        out.push(Finding::SignatureValueInvalid(
            "the SignatureValue is not base64 text".into(),
        ));
        return out;
    };
    if certs.is_empty() {
        out.push(Finding::NotVerified(
            "KeyInfo carries no X.509 certificate to verify the signature with".into(),
        ));
        return out;
    }
    let verifies = |c: &Cert| -> Result<bool, String> {
        let key = c.rsa_key()?;
        Ok(x509::verify_pkcs1(&key, sig_hash, &signed_info, &sig))
    };
    // The Signer's certificate first, then the others.
    let order: Vec<usize> = named
        .into_iter()
        .chain((0..certs.len()).filter(|i| Some(*i) != named))
        .collect();
    let mut signing: Option<usize> = None;
    let mut key_errors = Vec::new();
    for i in order {
        match verifies(&certs[i].1) {
            Ok(true) => {
                signing = Some(i);
                break;
            }
            Ok(false) => {}
            Err(e) => key_errors.push(format!("certificate {}: {e}", certs[i].0)),
        }
    }
    match (signing, named) {
        (Some(s), Some(n)) if s != n => {
            out.push(Finding::SignerNotSigningCertificate(format!(
                "the Signer names '{}', but the signature was made with the key of '{}'",
                certs[n].1.subject_text(),
                certs[s].1.subject_text()
            )));
        }
        (None, _) if key_errors.len() == certs.len() => {
            out.push(Finding::NotVerified(format!(
                "no certificate of KeyInfo has a key imferno verifies with ({})",
                key_errors.join("; ")
            )));
            return out;
        }
        (None, _) => {
            let with = match named {
                Some(n) => format!("the Signer's certificate '{}'", certs[n].1.subject_text()),
                None => "any certificate of KeyInfo".into(),
            };
            out.push(Finding::SignatureValueInvalid(format!(
                "the SignatureValue does not verify with {with}"
            )));
        }
        _ => {}
    }

    // 3. The chain of the signing certificate (or of the one the Signer
    // names, when none verified).
    if let Some(start) = signing.or(named) {
        chain_findings(&certs, start, &mut out);
    }
    out
}

/// What is wrong with an `X509IssuerSerial` (`name`, `serial`) for
/// `cert`, if anything; a name that is not RFC 2253 is reported in `out`.
fn issuer_serial_problem(
    name: &str,
    serial: &str,
    cert: &Cert,
    out: &mut Vec<Finding>,
) -> Option<String> {
    let mut problems = Vec::new();
    match x509::canonical_serial(serial) {
        Some(s) if s == cert.serial() => {}
        _ => problems.push(format!(
            "X509SerialNumber '{}' but the certificate's serial number is {}",
            serial.trim(),
            cert.serial()
        )),
    }
    match x509::parse_rfc2253(name) {
        Ok(dn) => {
            if x509::dn_matches(&dn, cert.issuer()) == Some(false) {
                problems.push(format!(
                    "X509IssuerName '{name}' but the certificate's issuer is '{}'",
                    cert.issuer()
                ));
            }
        }
        Err(e) => out.push(Finding::IssuerNameNotRfc2253(format!(
            "X509IssuerName '{name}': {e}"
        ))),
    }
    (!problems.is_empty()).then(|| problems.join("; "))
}

/// Walk from certificate `start` up to a self-signed root, through the
/// certificates of `certs`, checking each signature.
fn chain_findings(certs: &[(usize, Cert)], start: usize, out: &mut Vec<Finding>) {
    let mut cur = start;
    let mut seen = vec![false; certs.len()];
    loop {
        seen[cur] = true;
        let c = &certs[cur].1;
        if x509::names_equal(c.issuer(), c.subject()) {
            match c.signed_by(c) {
                Ok(true) => {}
                Ok(false) => out.push(Finding::ChainIncomplete(format!(
                    "the root certificate '{}' is not signed by its own key",
                    c.subject_text()
                ))),
                Err(e) => out.push(Finding::NotVerified(format!(
                    "the signature of certificate '{}' was not checked: {e}",
                    c.subject_text()
                ))),
            }
            return;
        }
        let Some(issuer) = certs
            .iter()
            .position(|(_, i)| x509::names_equal(i.subject(), c.issuer()))
        else {
            out.push(Finding::ChainIncomplete(format!(
                "KeyInfo has no certificate of '{}', the issuer of '{}'",
                c.issuer(),
                c.subject_text()
            )));
            return;
        };
        match c.signed_by(&certs[issuer].1) {
            Ok(true) => {}
            Ok(false) => {
                out.push(Finding::ChainIncomplete(format!(
                    "certificate '{}' is not signed by the key of '{}', the certificate of its \
                     issuer in KeyInfo",
                    c.subject_text(),
                    certs[issuer].1.subject_text()
                )));
                return;
            }
            Err(e) => {
                out.push(Finding::NotVerified(format!(
                    "the signature of certificate '{}' was not checked: {e}",
                    c.subject_text()
                )));
                return;
            }
        }
        if seen[issuer] {
            out.push(Finding::ChainIncomplete(
                "the certificates of KeyInfo issue each other in a loop".into(),
            ));
            return;
        }
        cur = issuer;
    }
}

fn not_canonical(what: &str, e: &C14nError) -> Finding {
    Finding::NotVerified(format!("the {what} could not be canonicalized: {e}"))
}

#[cfg(test)]
#[path = "verify_tests.rs"]
mod tests;

fn algos(values: &[Option<String>]) -> String {
    if values.is_empty() {
        return "(none)".into();
    }
    values
        .iter()
        .map(|v| v.as_deref().unwrap_or("(no Algorithm)"))
        .collect::<Vec<_>>()
        .join(", ")
}
