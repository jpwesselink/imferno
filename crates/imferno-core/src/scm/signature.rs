//! Verification of the Signature of a Sidecar Composition Map (ST 2067-9
//! §7.2.4, §7.2.5). ST 2067-9 constrains neither the algorithms nor the
//! certificate chain, so only whether the signature verifies and whether
//! the Signer names the signing certificate are reported, and (ST 2067-2:2020
//! §6.10) the ST 430-2 profile of the signing certificate; see
//! [`crate::dsig::verify`].

use super::SidecarCompositionMap;
use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::st2067_2::St2067_2Edition;
use crate::catalogue::st2067_9::{self, St2067_9Edition};
use crate::diagnostics::ValidationIssue;
use crate::dsig::profile::Scope;
use crate::dsig::verify::{self, Finding};

/// The signature findings of the SCM `scm` with source `xml`, at `path`.
pub(crate) fn issues(xml: &str, scm: &SidecarCompositionMap, path: &str) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    if !scm.has_signature {
        return out;
    }
    let name = crate::diagnostics::short_name(path);
    let form = crate::dsig::read_with(xml, Some(super::SCM_NAMESPACE));
    let mut not_verified = Vec::new();
    let mut not_validated_2020 = Vec::new();
    if form.too_deep {
        not_verified.push(format!(
            "its elements nest deeper than {} levels",
            crate::dsig::MAX_DEPTH
        ));
    }
    // The form of X509IssuerName is not reported for an SCM.
    let outcome = verify::verify_all(xml, &form, crate::dsig::x509::NameForm::Rfc4514);
    // ST 2067-2:2020 §6.10: the certificate that signed an SCM conforms
    // to ST 430-2. The 2013 and 2016 editions do not say so; the finding
    // is kept only for a package of the 2020 edition.
    match crate::dsig::profile::issues(
        &outcome,
        Scope::SigningCertificate,
        St2067_2Edition::V2020,
        "Sidecar Composition Map",
    ) {
        Ok(issues) => out.extend(issues.into_iter().map(|i| {
            let at = i.location.path.clone().unwrap_or_default();
            i.with_file(path)
                .with_path(format!("SidecarCompositionMap/{at}"))
                .with_context("scm_id", scm.id.to_string())
        })),
        // Kept, like the findings, for a package of the 2020 edition only.
        Err(why) if form.signature => not_validated_2020.push(why),
        Err(_) => {}
    }
    for finding in outcome.findings {
        let at = format!("SidecarCompositionMap/{}", finding.path());
        let (rule, message, detail) = match finding {
            Finding::DigestMismatch(d) => (
                &st2067_9::SignatureDigestMismatch,
                format!("Sidecar Composition Map '{name}' was changed after it was signed."),
                d,
            ),
            Finding::SignatureValueInvalid(d) => (
                &st2067_9::SignatureValueInvalid,
                format!("The signature of Sidecar Composition Map '{name}' does not verify."),
                d,
            ),
            Finding::SignerNotSigningCertificate(d) => (
                &st2067_9::SignerNotSigningCertificate,
                format!(
                    "The Signer of Sidecar Composition Map '{name}' does not name the \
                     certificate that signed it."
                ),
                d,
            ),
            // Not required by ST 2067-9.
            Finding::ChainIncomplete(..)
            | Finding::IssuerSerialMismatch(..)
            | Finding::IssuerNameNotRfc2253(..)
            | Finding::IssuerNameNotStrict(..) => continue,
            Finding::NotVerified(d) => {
                not_verified.push(d);
                continue;
            }
        };
        out.push(
            ValidationIssue::from_rule(rule, St2067_9Edition::V2018, message)
                .with_detail(detail)
                .with_file(path)
                .with_path(at)
                .with_context("scm_id", scm.id.to_string()),
        );
    }
    if !not_verified.is_empty() {
        out.push(
            ValidationIssue::from_rule(
                &imferno::SignatureNotValidated,
                ImfernoEdition::Current,
                format!(
                    "Skipped verifying part of the signature of Sidecar Composition Map '{name}'."
                ),
            )
            .with_detail(not_verified.join("; "))
            .with_file(path)
            .with_context("scm_id", scm.id.to_string()),
        );
    }
    if !not_validated_2020.is_empty() {
        out.push(
            ValidationIssue::from_rule(
                &imferno::SignatureNotValidated,
                ImfernoEdition::Current,
                format!(
                    "Skipped checking the signing certificate of Sidecar Composition Map \
                     '{name}'."
                ),
            )
            .with_detail(not_validated_2020.join("; "))
            .with_file(path)
            .with_context("scm_id", scm.id.to_string())
            .with_context(
                crate::dsig::profile::FOR_EDITION,
                crate::diagnostics::Edition::label(St2067_2Edition::V2020),
            ),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::dsig::test_signing::*;

    fn scm(signature: &str) -> String {
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<SidecarCompositionMap xmlns="http://www.smpte-ra.org/ns/2067-9/2018" xmlns:ds="http://www.w3.org/2000/09/xmldsig#">
  <Id>urn:uuid:5ad4cbe2-4a3d-4b7e-9f2a-3c0d8e7f6a51</Id>
  <Properties><IssueDate>2026-01-02T03:04:05Z</IssueDate></Properties>
  <SidecarAssetList/>
  {signature}
</SidecarCompositionMap>
"#
        );
        sign(&xml)
    }

    fn codes(xml: &str) -> Vec<String> {
        let scm = crate::scm::parse_scm(xml).expect("SCM parses");
        super::issues(xml, &scm, "SCM.xml")
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    #[test]
    fn a_non_conforming_signing_certificate_is_reported() {
        // The Signer names the bad-key certificate, which KeyInfo holds
        // with the root. The test key is not its key, so the signature does
        // not verify, and the certificate the Signer names is the one
        // checked.
        let s = format!(
            "<Signer>{}</Signer>",
            x509_data(&root_dn(), ROOT_SERIAL, None)
        );
        let ki = format!(
            "<ds:KeyInfo>{}{}</ds:KeyInfo>",
            x509_data(&root_dn(), "1", Some(BAD_KEY_CERT)),
            x509_data(&root_dn(), ROOT_SERIAL, Some(ROOT_CERT))
        );
        let sig = signature(SHA256, RSA_SHA256, &ki);
        let xml = scm(&format!(
            "{}{sig}",
            s.replace(ROOT_SERIAL, &cert(BAD_KEY_CERT).serial())
        ));
        let c = codes(&xml);
        for want in [
            "ST430-2:2017:5.2/CertificateSignatureAlgorithm",
            "ST430-2:2017:5.2/CertificatePublicKey",
            "ST430-2:2017:5.2/CertificateSerialNumber",
            "ST430-2:2017:6.2/CertificateValidityNotNested",
        ] {
            assert!(c.iter().any(|c| c == want), "{want} not in {c:?}");
        }
        let issue = super::issues(&xml, &crate::scm::parse_scm(&xml).unwrap(), "SCM.xml")
            .into_iter()
            .find(|i| i.code.ends_with("/CertificatePublicKey"))
            .unwrap();
        assert_eq!(
            issue
                .context
                .get("certificate_profile_of")
                .map(String::as_str),
            Some("ST 2067-2:2020 §6.10")
        );
    }

    #[test]
    fn scm_signatures_are_verified() {
        let xml = scm(&signer_and_signature());
        assert_eq!(codes(&xml), Vec::<String>::new());
        let changed = xml.replace("2026-01-02", "2026-01-03");
        assert_eq!(
            codes(&changed),
            ["ST2067-9:2018:7.2.5/SignatureDigestMismatch"]
        );
        let s = format!(
            "<Signer>{}</Signer>",
            x509_data(&root_dn(), ROOT_SERIAL, None)
        );
        let xml = scm(&format!("{s}{}", signature(SHA1, RSA_SHA1, &key_info())));
        assert_eq!(
            codes(&xml),
            ["ST2067-9:2018:7.2.4/SignerNotSigningCertificate"]
        );
        // The signature method is not supported: the certificate the
        // Signer names (the root) is taken as the signer's. It is a
        // correct CA certificate, so the CA rules find nothing; that it
        // is not a leaf certificate is information (ST 2067-2:2020 §6.10).
        let unsupported = xml.replace(RSA_SHA1, "urn:other");
        let c = codes(&unsupported);
        assert!(
            c.iter().all(|c| c.ends_with("/SignatureNotValidated")
                || c.ends_with("/SignerNotSigningCertificate")
                || c == "ST430-2:2017:B/CertificateSigningCertificateIsCa"),
            "{c:?}"
        );
        assert!(c
            .iter()
            .any(|c| c == "ST430-2:2017:B/CertificateSigningCertificateIsCa"));
        assert!(c.iter().any(|c| c.ends_with("/SignatureNotValidated")));
    }

    /// The schema of ST 2067-9:2018 (§7.2 Table 2) puts the Signature in
    /// the SCM namespace, its children in the XML Signature namespace: it
    /// is verified like a ds:Signature.
    #[test]
    fn a_signature_in_the_scm_namespace_is_verified() {
        let sig = signature(SHA256, RSA_SHA256, &key_info())
            .replacen("<ds:Signature>", "<Signature>", 1)
            .replacen("</ds:Signature>", "</Signature>", 1);
        let xml = scm(&format!("{}{sig}", signer()));
        assert!(xml.contains("</Signer><Signature>"), "{xml}");
        assert_eq!(codes(&xml), Vec::<String>::new());
        let changed = xml.replace("2026-01-02", "2026-01-03");
        assert_eq!(
            codes(&changed),
            ["ST2067-9:2018:7.2.5/SignatureDigestMismatch"]
        );
        // Elsewhere a Signature outside the XML Signature namespace is not
        // one.
        let form = crate::dsig::read(&xml);
        assert!(!form.signature && form.foreign_signature);
    }

    /// A ds:Signature and a Signature in the SCM namespace at the root:
    /// both count, so neither is cut from the digest and verified alone;
    /// the signature is reported as not verified, naming the two. (Such a
    /// document does not even parse as an SCM; the parsed form of the
    /// one-signature document stands in for it.)
    #[test]
    fn a_dsig_and_an_scm_signature_are_not_verified() {
        let sig = signature(SHA256, RSA_SHA256, &key_info());
        let scm_sig = sig.replacen("<ds:Signature>", "<Signature>", 1).replacen(
            "</ds:Signature>",
            "</Signature>",
            1,
        );
        let parsed = crate::scm::parse_scm(&scm(&format!("{}{sig}", signer()))).unwrap();
        for both in [format!("{sig}{scm_sig}"), format!("{scm_sig}{sig}")] {
            let xml = scm(&format!("{}{both}", signer()));
            let form = crate::dsig::read_with(&xml, Some(crate::scm::SCM_NAMESPACE));
            assert_eq!(form.signatures, 2);
            let found = super::issues(&xml, &parsed, "SCM.xml");
            let c: Vec<&str> = found.iter().map(|i| i.code.as_str()).collect();
            assert!(
                c.iter().all(|c| c.ends_with("/SignatureNotValidated")),
                "{c:?}"
            );
            let detail = found
                .iter()
                .find_map(|i| i.detail.as_deref())
                .unwrap_or_default();
            assert!(detail.contains("2 Signature elements"), "{detail}");
        }
    }

    /// SignedInfo changed after signing: the document digest still
    /// verifies, the signature value does not.
    #[test]
    fn a_changed_signed_info_does_not_verify() {
        let xml = scm(&signer_and_signature()).replacen(
            "<ds:SignedInfo>\n  <ds:Canon",
            "<ds:SignedInfo>\n   <ds:Canon",
            1,
        );
        assert_eq!(codes(&xml), ["ST2067-9:2018:7.2.5/SignatureValueInvalid"]);
    }
}
