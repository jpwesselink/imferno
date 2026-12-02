use super::super::test_signing::*;
use super::*;

const OPENSSL_CPL: &str = include_str!("../../tests/fixtures/dsig/signed-cpl.xml");
const OPENSSL_PKL: &str = include_str!("../../tests/fixtures/dsig/signed-pkl.xml");

fn check(xml: &str) -> Vec<Finding> {
    verify(xml, &super::super::read(xml))
}

fn kinds(f: &[Finding]) -> Vec<&'static str> {
    f.iter()
        .map(|f| match f {
            Finding::DigestMismatch(_) => "digest",
            Finding::SignatureValueInvalid(_) => "value",
            Finding::SignerNotSigningCertificate(_) => "signer",
            Finding::ChainIncomplete(_) => "chain",
            Finding::IssuerSerialMismatch(_) => "issuer-serial",
            Finding::IssuerNameNotRfc2253(_) => "rfc2253",
            Finding::NotVerified(_) => "not-verified",
        })
        .collect()
}

/// A small document signed with the test key.
fn signed(digest: &str, method: &str, signer: &str, key_info: &str) -> String {
    sign(&format!(
        "<?xml version=\"1.0\"?>\n<Doc xmlns=\"urn:test\" xmlns:ds=\"{}\" xml:lang=\"en\">\n  \
         <Id b=\"2\" a=\"1\">x &amp; y</Id>\n  {signer}{}\n</Doc>\n",
        c14n::DSIG_NS,
        signature(digest, method, key_info)
    ))
}

fn b64() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::STANDARD
}

#[test]
fn documents_signed_by_another_implementation_verify() {
    assert_eq!(check(OPENSSL_CPL), []);
    assert_eq!(check(OPENSSL_PKL), []);
    // With Windows line ends the canonical form, and so the signature, is
    // the same.
    assert_eq!(check(&OPENSSL_CPL.replace('\n', "\r\n")), []);
}

#[test]
fn changed_content_fails_the_digest() {
    let changed = OPENSSL_CPL.replace(">Test</ContentTitle>", ">Tset</ContentTitle>");
    assert_eq!(kinds(&check(&changed)), ["digest"]);
    // Another attribute order or quote character does not change the
    // canonical form.
    let same = OPENSSL_CPL.replace(r#"z="last" a="first""#, r#"a='first' z='last'"#);
    assert_eq!(check(&same), []);
    let changed = OPENSSL_PKL.replace("<Size>1</Size>", "<Size>2</Size>");
    assert_eq!(kinds(&check(&changed)), ["digest"]);
}

#[test]
fn changed_signed_info_fails_the_signature_value() {
    let changed = OPENSSL_CPL.replacen("\n    <ds:SignatureMethod", "\n     <ds:SignatureMethod", 1);
    assert_eq!(kinds(&check(&changed)), ["value"]);
    // A changed DigestValue fails both.
    let xml = signed(SHA256, RSA_SHA256, &signer(), &key_info());
    let dv = super::super::read(&xml).references[0]
        .digest_value
        .clone()
        .unwrap();
    let changed = xml.replace(&dv, "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=");
    assert_eq!(kinds(&check(&changed)), ["digest", "value"]);
}

#[test]
fn each_supported_algorithm_verifies() {
    for (digest, method) in [
        (SHA256, RSA_SHA256),
        (SHA1, RSA_SHA256),
        (SHA1, RSA_SHA1),
        (SHA256, RSA_SHA1),
    ] {
        let xml = signed(digest, method, &signer(), &key_info());
        assert_eq!(check(&xml), [], "{digest} {method}");
    }
}

#[test]
fn another_certificate_does_not_verify() {
    // KeyInfo carries the certificate of another key, with its own issuer
    // and serial: the signature does not verify, and the Signer names a
    // certificate KeyInfo does not carry.
    let ki = format!(
        "<ds:KeyInfo>{}</ds:KeyInfo>",
        x509_data(OTHER_DN, OTHER_SERIAL, Some(OTHER_CERT))
    );
    let xml = signed(SHA256, RSA_SHA256, &signer(), &ki);
    assert_eq!(kinds(&check(&xml)), ["signer", "value"]);
    // The certificate swapped in the openssl-signed document: its
    // X509IssuerSerial no longer names it either.
    let swapped = OPENSSL_CPL.replacen(&pem_body(SIGNER_CERT), &pem_body(OTHER_CERT), 1);
    let k = kinds(&check(&swapped));
    assert!(k.contains(&"value") && k.contains(&"issuer-serial"), "{k:?}");
}

#[test]
fn signer_names_the_signing_certificate() {
    // The Signer names the root certificate, which KeyInfo carries but
    // which did not sign.
    let s = format!("<Signer>{}</Signer>", x509_data(ROOT_DN, ROOT_SERIAL, None));
    let xml = signed(SHA256, RSA_SHA256, &s, &key_info());
    let f = check(&xml);
    assert_eq!(kinds(&f), ["signer"], "{f:?}");
    // Without X509Data in the Signer, the signing certificate is looked
    // up in KeyInfo.
    let xml = signed(
        SHA256,
        RSA_SHA256,
        "<Signer><ds:KeyName>k</ds:KeyName></Signer>",
        &key_info(),
    );
    assert_eq!(check(&xml), []);
}

#[test]
fn the_chain_is_checked() {
    // Without the root certificate.
    let only_signer = format!(
        "<ds:KeyInfo>{}</ds:KeyInfo>",
        x509_data(ROOT_DN, SIGNER_SERIAL, Some(SIGNER_CERT))
    );
    let xml = signed(SHA256, RSA_SHA256, &signer(), &only_signer);
    assert_eq!(kinds(&check(&xml)), ["chain"]);
    // A signer certificate whose own signature is damaged (its last byte):
    // the root did not sign it.
    let mut der = b64().decode(pem_body(SIGNER_CERT)).unwrap();
    *der.last_mut().unwrap() ^= 1;
    let ki = key_info().replace(&pem_body(SIGNER_CERT), &b64().encode(der));
    let xml = signed(SHA256, RSA_SHA256, &signer(), &ki);
    let f = check(&xml);
    assert_eq!(kinds(&f), ["chain"], "{f:?}");
    assert!(matches!(&f[0], Finding::ChainIncomplete(m) if m.contains("is not signed by")));
}

#[test]
fn issuer_serial_and_issuer_name() {
    let ki = format!(
        "<ds:KeyInfo>{}{}</ds:KeyInfo>",
        x509_data(ROOT_DN, "99", Some(SIGNER_CERT)),
        x509_data("CN=someone else", ROOT_SERIAL, Some(ROOT_CERT))
    );
    let xml = signed(SHA256, RSA_SHA256, &signer(), &ki);
    assert_eq!(kinds(&check(&xml)), ["issuer-serial", "issuer-serial"]);
    // Spaces and case still name the certificate; a name that is not
    // RFC 2253 is reported.
    let loose =
        "dnqualifier = dGVzdCByb290IGNhIGRucQ=, cn=.ROOT.test-only, OU=test.imferno, O=imferno test";
    let ki = format!(
        "<ds:KeyInfo>{}{}</ds:KeyInfo>",
        x509_data(loose, SIGNER_SERIAL, Some(SIGNER_CERT)),
        x509_data("CN=&lt;root&gt;", ROOT_SERIAL, Some(ROOT_CERT))
    );
    let xml = signed(SHA256, RSA_SHA256, &signer(), &ki);
    assert_eq!(kinds(&check(&xml)), ["rfc2253"]);
}

#[test]
fn unsupported_or_unreadable_parts_are_not_verified() {
    let xml = signed(SHA256, RSA_SHA256, &signer(), &key_info());
    for (from, to) in [
        (
            RSA_SHA256,
            "http://www.w3.org/2001/04/xmldsig-more#rsa-sha512",
        ),
        (SHA256, "http://www.w3.org/2001/04/xmlenc#sha512"),
        (
            "REC-xml-c14n-20010315\"",
            "REC-xml-c14n-20010315-unknown\"",
        ),
        (
            "#enveloped-signature\"",
            "#enveloped-signature\"/><ds:Transform Algorithm=\"urn:x\"",
        ),
    ] {
        let changed = xml.replacen(from, to, 1);
        assert_eq!(kinds(&check(&changed)), ["not-verified"], "{to}");
    }
    // A certificate that is not one.
    let changed = xml.replacen(&pem_body(ROOT_CERT), "AAAA", 1);
    let k = kinds(&check(&changed));
    assert!(k.contains(&"not-verified") && k.contains(&"chain"), "{k:?}");
    // No certificates at all.
    let xml = signed(
        SHA256,
        RSA_SHA256,
        "",
        "<ds:KeyInfo><ds:KeyName>k</ds:KeyName></ds:KeyInfo>",
    );
    assert_eq!(kinds(&check(&xml)), ["not-verified"]);
    // A SignatureValue that is not base64.
    let xml = signed(SHA256, RSA_SHA256, &signer(), &key_info());
    let sv = super::super::read(&xml).signature_value.unwrap();
    assert_eq!(kinds(&check(&xml.replace(&sv, "!!"))), ["value"]);
    // An entity the canonicalizer does not know.
    let changed = xml.replacen("x &amp; y", "x &ent; y", 1);
    assert_eq!(kinds(&check(&changed)), ["not-verified"]);
    // Unsigned documents: nothing.
    assert_eq!(check("<Doc/>"), []);
}
