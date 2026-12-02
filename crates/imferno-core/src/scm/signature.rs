//! Verification of the Signature of a Sidecar Composition Map (ST 2067-9
//! §7.2.4, §7.2.5). ST 2067-9 constrains neither the algorithms nor the
//! certificate chain, so only whether the signature verifies and whether
//! the Signer names the signing certificate are reported; see
//! [`crate::dsig::verify`].

use super::SidecarCompositionMap;
use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::st2067_9::{self, St2067_9Edition};
use crate::diagnostics::ValidationIssue;
use crate::dsig::verify::{self, Finding};

/// The signature findings of the SCM `scm` with source `xml`, at `path`.
pub(crate) fn issues(xml: &str, scm: &SidecarCompositionMap, path: &str) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    if !scm.has_signature {
        return out;
    }
    let name = crate::diagnostics::short_name(path);
    let form = crate::dsig::read(xml);
    let mut not_verified = Vec::new();
    if form.too_deep {
        not_verified.push(format!(
            "its elements nest deeper than {} levels",
            crate::dsig::MAX_DEPTH
        ));
    }
    for finding in verify::verify(xml, &form) {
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
            Finding::ChainIncomplete(_)
            | Finding::IssuerSerialMismatch(_)
            | Finding::IssuerNameNotRfc2253(_) => continue,
            Finding::NotVerified(d) => {
                not_verified.push(d);
                continue;
            }
        };
        out.push(
            ValidationIssue::from_rule(rule, St2067_9Edition::V2018, message)
                .with_detail(detail)
                .with_file(path)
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
    fn scm_signatures_are_verified() {
        let xml = scm(&signer_and_signature());
        assert_eq!(codes(&xml), Vec::<String>::new());
        let changed = xml.replace("2026-01-02", "2026-01-03");
        assert_eq!(
            codes(&changed),
            ["ST2067-9:2018:7.2.5/SignatureDigestMismatch"]
        );
        let s = format!("<Signer>{}</Signer>", x509_data(ROOT_DN, ROOT_SERIAL, None));
        let xml = scm(&format!("{s}{}", signature(SHA1, RSA_SHA1, &key_info())));
        assert_eq!(
            codes(&xml),
            ["ST2067-9:2018:7.2.4/SignerNotSigningCertificate"]
        );
        let unsupported = xml.replace(RSA_SHA1, "urn:other");
        let c = codes(&unsupported);
        assert!(
            c.iter().all(|c| c.ends_with("/SignatureNotValidated")
                || c.ends_with("/SignerNotSigningCertificate")),
            "{c:?}"
        );
        assert!(c.iter().any(|c| c.ends_with("/SignatureNotValidated")));
    }
}
