//! Signing documents in tests with the TEST-ONLY keys of
//! `tests/fixtures/dsig` (see `make-keys.sh` there).

use super::c14n;
use base64::Engine;
use rsa::pkcs8::DecodePrivateKey;
use rsa::Pkcs1v15Sign;
use sha2::{Digest, Sha256};

pub const SIGNER_CERT: &str = include_str!("../../tests/fixtures/dsig/test-only-signer.cert.pem");
pub const ROOT_CERT: &str = include_str!("../../tests/fixtures/dsig/test-only-root-ca.cert.pem");
pub const OTHER_CERT: &str = include_str!("../../tests/fixtures/dsig/test-only-other.cert.pem");
const SIGNER_KEY: &str = include_str!("../../tests/fixtures/dsig/test-only-signer.key.pem");

pub const SAME_NAME_ROOT_CERT: &str =
    include_str!("../../tests/fixtures/dsig/test-only-same-name-root.cert.pem");
pub const BAD_KEY_CERT: &str = include_str!("../../tests/fixtures/dsig/test-only-bad-key.cert.pem");
pub const BAD_NAMES_CERT: &str =
    include_str!("../../tests/fixtures/dsig/test-only-bad-names.cert.pem");
pub const BAD_CA_CERT: &str = include_str!("../../tests/fixtures/dsig/test-only-bad-ca.cert.pem");

/// The certificate of a PEM file.
pub fn cert(pem: &str) -> super::x509::Cert {
    super::x509::Cert::from_base64(&pem_body(pem)).expect("certificate")
}

/// The issuer of the signer and root certificates, in RFC 2253 form (the
/// dnQualifier is the root key's thumbprint, so it changes with the keys).
pub fn root_dn() -> String {
    cert(ROOT_CERT).subject().to_string()
}
pub const SIGNER_SERIAL: &str = "1234567890123456789";
pub const ROOT_SERIAL: &str = "4097";
pub const OTHER_DN: &str = "CN=other.test-only,O=imferno test";
pub const OTHER_SERIAL: &str = "7";

pub(crate) use super::verify::{C14N, RSA_SHA1, RSA_SHA256, SHA1, SHA256};

/// The base64 body of a PEM file.
pub fn pem_body(pem: &str) -> String {
    pem.lines().filter(|l| !l.starts_with("-----")).collect()
}

/// An `X509Data` with an `X509IssuerSerial` and, when given, an
/// `X509Certificate`.
pub fn x509_data(issuer: &str, serial: &str, cert_pem: Option<&str>) -> String {
    let cert = cert_pem
        .map(|p| format!("<ds:X509Certificate>{}</ds:X509Certificate>", pem_body(p)))
        .unwrap_or_default();
    format!(
        "<ds:X509Data><ds:X509IssuerSerial><ds:X509IssuerName>{issuer}</ds:X509IssuerName>\
         <ds:X509SerialNumber>{serial}</ds:X509SerialNumber></ds:X509IssuerSerial>{cert}</ds:X509Data>"
    )
}

/// The Signer naming the signer certificate.
pub fn signer() -> String {
    format!(
        "<Signer>{}</Signer>",
        x509_data(&root_dn(), SIGNER_SERIAL, None)
    )
}

/// The KeyInfo with the signer and root certificates.
pub fn key_info() -> String {
    format!(
        "<ds:KeyInfo>{}{}</ds:KeyInfo>",
        x509_data(&root_dn(), SIGNER_SERIAL, Some(SIGNER_CERT)),
        x509_data(&root_dn(), ROOT_SERIAL, Some(ROOT_CERT))
    )
}

/// A `ds:Signature` to sign with [`sign`]: the digest and signature value
/// are placeholders.
pub fn signature(digest: &str, method: &str, key_info: &str) -> String {
    format!(
        "<ds:Signature><ds:SignedInfo>\n  <ds:CanonicalizationMethod Algorithm=\"{C14N}\"/>\n  \
         <ds:SignatureMethod Algorithm=\"{method}\"/>\n  <ds:Reference URI=\"\">\
         <ds:Transforms><ds:Transform Algorithm=\"http://www.w3.org/2000/09/xmldsig#enveloped-signature\"/></ds:Transforms>\
         <ds:DigestMethod Algorithm=\"{digest}\"/><ds:DigestValue>DIGEST</ds:DigestValue></ds:Reference>\n\
         </ds:SignedInfo><ds:SignatureValue>SIGNATURE</ds:SignatureValue>{key_info}</ds:Signature>"
    )
}

/// The usual Signer and Signature: SHA-256 digest, RSA-SHA256, the
/// signer and root certificates.
pub fn signer_and_signature() -> String {
    format!("{}{}", signer(), signature(SHA256, RSA_SHA256, &key_info()))
}

/// Fill in the DigestValue and SignatureValue of the [`signature`] in
/// `xml`, signing with the TEST-ONLY signer key.
pub fn sign(xml: &str) -> String {
    let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    // A Signature in the SCM namespace (ST 2067-9) is signed like one in
    // the XML Signature namespace.
    let scm_ns = Some(crate::scm::SCM_NAMESPACE);
    let doc = c14n::document_without_signature_in(xml, scm_ns).expect("canonical document");
    let digest = if xml.contains(&format!("DigestMethod Algorithm=\"{SHA1}\"")) {
        sha1::Sha1::digest(&doc).to_vec()
    } else {
        Sha256::digest(&doc).to_vec()
    };
    let xml = xml.replacen("DIGEST", &b64(&digest), 1);
    let si = c14n::signed_info_in(&xml, false, scm_ns).expect("canonical SignedInfo");
    let key_der = base64::engine::general_purpose::STANDARD
        .decode(pem_body(SIGNER_KEY))
        .expect("PEM body");
    let key = rsa::PrivateKey::from_pkcs8_der(&key_der).expect("PKCS#8 key");
    let sig = if xml.contains(&format!("SignatureMethod Algorithm=\"{RSA_SHA1}\"")) {
        key.sign(Pkcs1v15Sign::new::<sha1::Sha1>(), &sha1::Sha1::digest(&si))
    } else {
        key.sign(Pkcs1v15Sign::new::<Sha256>(), &Sha256::digest(&si))
    }
    .expect("RSA signature");
    xml.replacen("SIGNATURE", &b64(&sig), 1)
}
