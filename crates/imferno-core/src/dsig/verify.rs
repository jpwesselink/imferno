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
//! by the next. The ST 430-2 certificate profile of those certificates is
//! checked in [`super::profile`]. Whether that root is trusted, and whether
//! a certificate was revoked or valid at signing time, cannot be seen in
//! the files and are not checked: a verified signature shows that the
//! document is unchanged and that its certificates are consistent with
//! each other, not that the signer is trusted.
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
    /// (The number of the `KeyInfo` `X509Data`, from 1, of the certificate
    /// whose issuer is missing or did not sign it.)
    ChainIncomplete(String, usize),
    /// An `X509IssuerSerial` does not name the certificate of its
    /// `X509Data` (the number of the `KeyInfo` `X509Data`, from 1).
    IssuerSerialMismatch(String, usize),
    /// An `X509IssuerName` is not an RFC 2253 name: the Signer's (`None`)
    /// or that of a `KeyInfo` `X509Data` (its number, from 1).
    IssuerNameNotRfc2253(String, Option<usize>),
    /// An `X509IssuerName` names its certificate's issuer but is written
    /// otherwise than RFC 2253 §2 writes that name: the Signer's (`None`)
    /// or that of a `KeyInfo` `X509Data` (its number, from 1).
    IssuerNameNotStrict(String, Option<usize>),
    /// Part of the signature could not be verified; the text says what
    /// and why.
    NotVerified(String),
}

impl Finding {
    /// The element of the document the finding is about, as an element
    /// path below the root element (local names).
    pub(crate) fn path(&self) -> String {
        match self {
            Finding::DigestMismatch(_) => "Signature/SignedInfo/Reference/DigestValue".into(),
            Finding::SignatureValueInvalid(_) => "Signature/SignatureValue".into(),
            Finding::SignerNotSigningCertificate(_) => "Signer/X509Data/X509IssuerSerial".into(),
            Finding::ChainIncomplete(_, n) => format!("Signature/KeyInfo/X509Data[{n}]"),
            Finding::IssuerSerialMismatch(_, n) => {
                format!("Signature/KeyInfo/X509Data[{n}]/X509IssuerSerial")
            }
            Finding::IssuerNameNotRfc2253(_, None) | Finding::IssuerNameNotStrict(_, None) => {
                "Signer/X509Data/X509IssuerSerial/X509IssuerName".into()
            }
            Finding::IssuerNameNotRfc2253(_, Some(n))
            | Finding::IssuerNameNotStrict(_, Some(n)) => {
                format!("Signature/KeyInfo/X509Data[{n}]/X509IssuerSerial/X509IssuerName")
            }
            Finding::NotVerified(_) => "Signature".into(),
        }
    }
}

fn b64(text: &str) -> Option<Vec<u8>> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    base64::engine::general_purpose::STANDARD
        .decode(compact)
        .ok()
}

/// What verification found, with the certificates of `KeyInfo` and the
/// signer's chain among them, for the profile checks of
/// [`super::profile`].
pub(crate) struct Outcome {
    pub findings: Vec<Finding>,
    /// The certificates of `KeyInfo` that could be read, each with the
    /// number of its `X509Data` (from 1).
    pub certs: Vec<(usize, Cert)>,
    /// The signer's certificate and its issuers up to the root (or as far
    /// as `KeyInfo` holds them), as indices into `certs`; empty when the
    /// signer's certificate is not known.
    pub chain: Vec<usize>,
    /// Why `chain` is empty, when it is.
    pub no_chain: Option<String>,
}

/// The findings of [`verify_all`], X509IssuerName compared with
/// RFC 2253 §2.
#[cfg(test)]
pub(crate) fn verify(xml: &str, form: &DsigForm) -> Vec<Finding> {
    verify_all(xml, form, x509::NameForm::Rfc2253).findings
}

/// Verify the signature of the document `xml`, whose form is `form`,
/// keeping the certificates and the signer's chain. No findings for a
/// document without a `Signature` (but one outside the XML Signature
/// namespace) or one whose form could not be read to the end (reported
/// elsewhere). An `X509IssuerName` that names its issuer is compared
/// with the form `names` (see [`x509::strict_form_problems`]).
pub(crate) fn verify_all(xml: &str, form: &DsigForm, names: x509::NameForm) -> Outcome {
    let mut out = Vec::new();
    let mut certs: Vec<(usize, Cert)> = Vec::new();
    let done = |findings, certs, why: &str| Outcome {
        findings,
        certs,
        chain: Vec::new(),
        no_chain: Some(why.to_string()),
    };
    if form.too_deep {
        return done(out, certs, "the document was not read to the end");
    }
    if let Some(why) = &form.unreadable {
        out.push(Finding::NotVerified(why.clone()));
        return done(out, certs, "the document was not read to the end");
    }
    if !form.signature {
        if form.foreign_signature {
            out.push(Finding::NotVerified(format!(
                "Signature is not in the XML Signature namespace ({})",
                c14n::DSIG_NS
            )));
        }
        return done(out, certs, "there is no XML Signature");
    }
    if form.signatures > 1 {
        out.push(Finding::NotVerified(format!(
            "the root element has {} Signature elements",
            form.signatures
        )));
        return done(out, certs, "there is more than one Signature");
    }

    // The certificates of KeyInfo, and whether each X509IssuerSerial
    // names the certificate next to it.
    if form.key_info_x509.len() > MAX_CERTIFICATES {
        out.push(Finding::NotVerified(format!(
            "KeyInfo holds {} X509Data elements; imferno reads at most {MAX_CERTIFICATES}",
            form.key_info_x509.len()
        )));
        return done(out, certs, "KeyInfo holds too many certificates");
    }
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
            if let Some(problem) = issuer_serial_problem(name, serial, &cert, n, names, &mut out) {
                out.push(Finding::IssuerSerialMismatch(
                    format!("X509Data {n} ({}): {problem}", cert.subject_text()),
                    n,
                ));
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
            out.push(Finding::IssuerNameNotRfc2253(
                format!("Signer X509IssuerName '{name}': {e}"),
                None,
            ));
        }
        let serial_ok = |c: &Cert| x509::canonical_serial(serial).as_deref() == Some(&c.serial());
        named = certs.iter().position(|(_, c)| {
            serial_ok(c)
                && match &parsed {
                    Ok(dn) => x509::dn_matches(dn, c.issuer()).unwrap_or(true),
                    Err(_) => true,
                }
        });
        if let (Some(i), Ok(dn)) = (named, &parsed) {
            let issuer = certs[i].1.issuer();
            if x509::dn_matches(dn, issuer) == Some(true) {
                let problems = x509::strict_form_problems(name, issuer, names);
                if !problems.is_empty() {
                    out.push(Finding::IssuerNameNotStrict(
                        format!("Signer X509IssuerName '{name}': {}", problems.join("; ")),
                        None,
                    ));
                }
            }
        }
        if named.is_none() {
            out.push(Finding::SignerNotSigningCertificate(format!(
                "the Signer names the certificate with serial number {} issued by '{name}', \
                 which KeyInfo does not carry",
                serial.trim()
            )));
        }
    }

    // Algorithms. The digest of the document needs a supported Reference;
    // the SignatureValue also a supported canonicalization and
    // SignatureMethod.
    let mut can_sign = true;
    let mut can_digest = true;
    let with_comments = match form.canonicalization.as_slice() {
        [Some(a)] if a == C14N => false,
        [Some(a)] if a == C14N_COMMENTS => true,
        other => {
            out.push(Finding::NotVerified(format!(
                "the CanonicalizationMethod {} is not one imferno supports",
                algos(other)
            )));
            can_sign = false;
            false
        }
    };
    let sig_hash = match form.signature_method.as_slice() {
        [Some(a)] if a == RSA_SHA256 => Some(Hash::Sha256),
        [Some(a)] if a == RSA_SHA1 => Some(Hash::Sha1),
        other => {
            out.push(Finding::NotVerified(format!(
                "the SignatureMethod {} is not one imferno supports",
                algos(other)
            )));
            None
        }
    };
    let reference = match form.references.as_slice() {
        [r] => Some(r),
        refs => {
            out.push(Finding::NotVerified(format!(
                "SignedInfo has {} Reference elements; imferno verifies one",
                refs.len()
            )));
            None
        }
    };
    let mut digest_hash = None;
    if let Some(r) = reference {
        if r.uri.as_deref() != Some("") {
            out.push(Finding::NotVerified(
                "the Reference does not have URI=\"\"".into(),
            ));
            can_digest = false;
        }
        let transforms_ok = match r.transforms.as_slice() {
            [Some(t)] => t == ENVELOPED,
            [Some(t), Some(c)] => t == ENVELOPED && c == C14N,
            _ => false,
        };
        if !transforms_ok {
            out.push(Finding::NotVerified(format!(
                "the Reference transforms {} are not the enveloped-signature transform",
                algos(&r.transforms)
            )));
            can_digest = false;
        }
        digest_hash = match r.digest_methods.as_slice() {
            [Some(a)] if a == SHA1 => Some(Hash::Sha1),
            [Some(a)] if a == SHA256 => Some(Hash::Sha256),
            other => {
                out.push(Finding::NotVerified(format!(
                    "the DigestMethod {} is not one imferno supports",
                    algos(other)
                )));
                None
            }
        };
    }
    // Core validation verifies the SignatureValue only after the
    // Reference.
    can_sign &= can_digest && digest_hash.is_some();
    let reference = reference.filter(|_| can_digest);

    // 1. Reference validation, whenever the Reference is supported, also
    // when the SignatureMethod is not: a changed document is reported.
    if let (Some(reference), Some(digest_hash)) = (reference, digest_hash) {
        match c14n::document_without_signature_in(xml, form.signature_ns.as_deref()) {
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
                can_sign = false;
            }
        }
    }

    // 2. Signature validation.
    let signing = match sig_hash.filter(|_| can_sign) {
        Some(sig_hash) => {
            signature_validation(xml, form, with_comments, sig_hash, &certs, named, &mut out)
        }
        None => None,
    };

    // 3. The chain of the signing certificate (or of the one the Signer
    // names, when none verified or the signature could not be checked).
    let mut chain = Vec::new();
    let no_chain = match signing.or(named) {
        Some(start) => {
            chain = chain_findings(&certs, start, &mut out);
            None
        }
        None if certs.is_empty() => Some("KeyInfo carries no certificate that could be read".into()),
        None => Some("the signer's certificate is not known: the Signer names none of KeyInfo and no certificate verified the signature".into()),
    };
    Outcome {
        findings: out,
        certs,
        chain,
        no_chain,
    }
}

/// Check the `SignatureValue`; the index in `certs` of the certificate
/// whose key verifies it.
fn signature_validation(
    xml: &str,
    form: &DsigForm,
    with_comments: bool,
    sig_hash: Hash,
    certs: &[(usize, Cert)],
    named: Option<usize>,
    out: &mut Vec<Finding>,
) -> Option<usize> {
    let signed_info = match c14n::signed_info_in(xml, with_comments, form.signature_ns.as_deref()) {
        Ok(s) => s,
        Err(e) => {
            out.push(not_canonical("SignedInfo", &e));
            return None;
        }
    };
    let Some(sig) = form.signature_value.as_deref().and_then(b64) else {
        out.push(Finding::SignatureValueInvalid(
            "the SignatureValue is not base64 text".into(),
        ));
        return None;
    };
    if certs.is_empty() {
        out.push(Finding::NotVerified(
            "KeyInfo carries no X.509 certificate to verify the signature with".into(),
        ));
        return None;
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
    signing
}

/// What is wrong with an `X509IssuerSerial` (`name`, `serial`) for
/// `cert`, if anything; a name that is not RFC 2253, or not written in
/// the form `names`, is reported in `out`.
fn issuer_serial_problem(
    name: &str,
    serial: &str,
    cert: &Cert,
    n: usize,
    names: x509::NameForm,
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
        Ok(dn) => match x509::dn_matches(&dn, cert.issuer()) {
            Some(false) => problems.push(format!(
                "X509IssuerName '{name}' but the certificate's issuer is '{}'",
                cert.issuer()
            )),
            Some(true) => {
                let strict = x509::strict_form_problems(name, cert.issuer(), names);
                if !strict.is_empty() {
                    out.push(Finding::IssuerNameNotStrict(
                        format!("X509IssuerName '{name}': {}", strict.join("; ")),
                        Some(n),
                    ));
                }
            }
            None => {}
        },
        Err(e) => out.push(Finding::IssuerNameNotRfc2253(
            format!("X509IssuerName '{name}': {e}"),
            Some(n),
        )),
    }
    (!problems.is_empty()).then(|| problems.join("; "))
}

/// Walk from certificate `start` up to a self-signed root, through the
/// certificates of `certs`, checking each signature; the certificates
/// walked, as indices into `certs`. The issuer of a certificate is a
/// certificate whose subject is its issuer name and whose key verifies its
/// signature; of several with that subject (a renewed issuer keeps its
/// name), those whose key its AuthorityKeyIdentifier names are tried first.
fn chain_findings(certs: &[(usize, Cert)], start: usize, out: &mut Vec<Finding>) -> Vec<usize> {
    let mut cur = start;
    let mut chain = vec![start];
    loop {
        let (n, c) = (certs[cur].0, &certs[cur].1);
        if x509::names_equal(c.issuer(), c.subject()) {
            match c.signed_by(c) {
                Ok(true) => {}
                Ok(false) => out.push(Finding::ChainIncomplete(
                    format!(
                        "the root certificate '{}' is not signed by its own key",
                        c.subject_text()
                    ),
                    n,
                )),
                Err(e) => out.push(Finding::NotVerified(format!(
                    "the signature of certificate '{}' was not checked: {e}",
                    c.subject_text()
                ))),
            }
            return chain;
        }
        let mut candidates: Vec<usize> = (0..certs.len())
            .filter(|&i| i != cur && x509::names_equal(certs[i].1.subject(), c.issuer()))
            .collect();
        if candidates.is_empty() {
            out.push(Finding::ChainIncomplete(
                format!(
                    "KeyInfo has no certificate of '{}', the issuer of '{}'",
                    c.issuer(),
                    c.subject_text()
                ),
                n,
            ));
            return chain;
        }
        candidates.sort_by_key(|&i| c.authority_key_names(&certs[i].1) != Some(true));
        let mut issuer = None;
        let mut error = None;
        for &i in &candidates {
            match c.signed_by(&certs[i].1) {
                Ok(true) => {
                    issuer = Some(i);
                    break;
                }
                Ok(false) => {}
                Err(e) => {
                    error.get_or_insert(e);
                }
            }
        }
        let Some(issuer) = issuer else {
            match error {
                Some(e) => out.push(Finding::NotVerified(format!(
                    "the signature of certificate '{}' was not checked: {e}",
                    c.subject_text()
                ))),
                None => out.push(Finding::ChainIncomplete(
                    format!(
                        "certificate '{}' is not signed by the key of '{}', the certificate of \
                         its issuer in KeyInfo",
                        c.subject_text(),
                        certs[candidates[0]].1.subject_text()
                    ),
                    n,
                )),
            }
            return chain;
        };
        if chain.contains(&issuer) {
            out.push(Finding::ChainIncomplete(
                "the certificates of KeyInfo issue each other in a loop".into(),
                n,
            ));
            return chain;
        }
        chain.push(issuer);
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
