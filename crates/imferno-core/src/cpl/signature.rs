//! The Signature of a CPL: its form (ST 2067-2 §6.9) and its verification
//! (ST 2067-3 §6.1.17, §6.1.18; the certificate chain and X509Data of
//! ST 2067-2 §6.9) and the ST 430-2 profile of the signing certificate
//! (ST 2067-2 §6.10). See [`crate::dsig`].

use super::CompositionPlaylist;
use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::catalogue::st2067_3::{self, St2067_3Edition};
use crate::diagnostics::{Location, ValidationIssue};
use crate::dsig::profile::Scope;
use crate::dsig::verify::{self, Finding, SHA256};
use crate::dsig::x509::NameForm;
use crate::dsig::FormKind;

/// The signature findings of `cpl`: under ST 2067-2 edition `spec_ed`
/// (§6.9) and ST 2067-3 edition `cpl_ed` (§6.1.17, §6.1.18). Nothing for
/// an unsigned CPL or one without its source text.
pub(crate) fn issues(
    cpl: &CompositionPlaylist,
    spec_ed: St2067_2Edition,
    cpl_ed: St2067_3Edition,
) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let Some(xml) = cpl.source_xml.as_deref() else {
        return out;
    };
    if !cpl.has_signature {
        return out;
    }
    let loc = || Location::new().with_cpl(cpl.id);
    let form = crate::dsig::read(xml);
    if form.too_deep {
        // With a Signer, the ST 2067-3 Signer check reports it.
        if !cpl.has_signer {
            out.push(
                ValidationIssue::from_rule(
                    &imferno::SignatureNotValidated,
                    ImfernoEdition::Current,
                    "Skipped checking the Signature of the CPL.",
                )
                .with_detail(format!(
                    "Its elements nest deeper than {} levels",
                    crate::dsig::MAX_DEPTH
                ))
                .with_location(loc()),
            );
        }
        return out;
    }
    for f in crate::dsig::form_findings(&form, "the CPL", SHA256, "SHA-256") {
        let rule = match f.kind {
            FormKind::KeyInfoMissing => &st2067_2::SignatureKeyInfoMissing,
            FormKind::NotEnveloped => &st2067_2::SignatureNotEnveloped,
            FormKind::DigestMethod => &st2067_2::SignatureDigestMethod,
            FormKind::Transform => &st2067_2::SignatureTransform,
            FormKind::CanonicalizationMethod => &st2067_2::SignatureCanonicalizationMethod,
            FormKind::SignatureMethod => &st2067_2::SignatureMethod,
            FormKind::X509Data => &st2067_2::SignatureX509Data,
        };
        let mut issue = ValidationIssue::from_rule(rule, spec_ed, f.message)
            .with_location(Location::cpl_element(cpl.id, f.path));
        if !f.detail.is_empty() {
            issue = issue.with_detail(f.detail);
        }
        out.push(issue);
    }
    let mut not_verified = Vec::new();
    // XML Signature 1.0 (2013, 2016) points X509IssuerName to RFC 2253,
    // XML Signature 1.1 (2020) to RFC 4514.
    let names = match spec_ed {
        St2067_2Edition::V2013 | St2067_2Edition::V2016 => NameForm::Rfc2253,
        St2067_2Edition::V2020 => NameForm::Rfc4514,
    };
    let outcome = verify::verify_all(xml, &form, names);
    // The ST 430-2 profile of the signing certificate (§6.10).
    match crate::dsig::profile::issues(&outcome, Scope::SigningCertificate, spec_ed, "CPL") {
        Ok(issues) => out.extend(issues.into_iter().map(|i| {
            let path = i.location.path.clone().unwrap_or_default();
            i.with_location(Location::cpl_element(cpl.id, path))
        })),
        Err(why) if form.signature => not_verified.push(why),
        Err(_) => {}
    }
    for finding in outcome.findings {
        let at = Location::cpl_element(cpl.id, finding.path());
        let issue = match finding {
            Finding::DigestMismatch(d) => ValidationIssue::from_rule(
                &st2067_3::SignatureDigestMismatch,
                cpl_ed,
                "The CPL was changed after it was signed.",
            )
            .with_detail(d),
            Finding::SignatureValueInvalid(d) => ValidationIssue::from_rule(
                &st2067_3::SignatureValueInvalid,
                cpl_ed,
                "The signature of the CPL does not verify.",
            )
            .with_detail(d),
            Finding::SignerNotSigningCertificate(d) => ValidationIssue::from_rule(
                &st2067_3::SignerNotSigningCertificate,
                cpl_ed,
                "The Signer of the CPL does not name the certificate that signed it.",
            )
            .with_detail(d),
            Finding::ChainIncomplete(d, _) => ValidationIssue::from_rule(
                &st2067_2::SignatureChainIncomplete,
                spec_ed,
                "The KeyInfo of the CPL does not hold the signer's whole certificate chain.",
            )
            .with_detail(d),
            Finding::IssuerSerialMismatch(d, _) => ValidationIssue::from_rule(
                &st2067_2::SignatureIssuerSerialMismatch,
                spec_ed,
                "An X509IssuerSerial of the CPL does not name the certificate next to it.",
            )
            .with_detail(d),
            Finding::IssuerNameNotRfc2253(d, _) => ValidationIssue::from_rule(
                &st2067_2::SignatureIssuerName,
                spec_ed,
                "An X509IssuerName of the CPL is not an RFC 2253 name.",
            )
            .with_detail(d),
            Finding::IssuerNameNotStrict(d, _) => ValidationIssue::from_rule(
                &st2067_2::SignatureIssuerNameNotStrict,
                spec_ed,
                "An X509IssuerName of the CPL names the right issuer but is not written the way RFC 2253 writes names.",
            )
            .with_detail(d),
            Finding::NotVerified(d) => {
                not_verified.push(d);
                continue;
            }
        };
        out.push(issue.with_location(at));
    }
    if !not_verified.is_empty() {
        out.push(
            ValidationIssue::from_rule(
                &imferno::SignatureNotValidated,
                ImfernoEdition::Current,
                "Skipped verifying part of the signature of the CPL.",
            )
            .with_detail(not_verified.join("; "))
            .with_location(loc()),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::dsig::test_signing::*;
    use crate::validation::{
        ConstraintsValidator, CoreConstraints2013, CoreConstraints2016, CoreConstraints2020,
    };

    /// A 2016 CPL with `signature` (Signer and Signature), parsed.
    fn cpl(signature: &str) -> super::CompositionPlaylist {
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2016" xmlns:ds="http://www.w3.org/2000/09/xmldsig#">
  <Id>urn:uuid:8ad4cbe2-4a3d-4b7e-9f2a-3c0d8e7f6a51</Id>
  <IssueDate>2026-01-02T03:04:05Z</IssueDate>
  <ContentTitle>Signed</ContentTitle>
  <EditRate>24 1</EditRate>
  <SegmentList><Segment><Id>urn:uuid:1ad4cbe2-4a3d-4b7e-9f2a-3c0d8e7f6a51</Id><SequenceList/></Segment></SegmentList>
  {signature}
</CompositionPlaylist>
"#
        );
        let xml = if xml.contains("DIGEST") {
            sign(&xml)
        } else {
            xml
        };
        crate::cpl::parse_cpl(&xml).expect("CPL parses")
    }

    fn codes(cpl: &super::CompositionPlaylist) -> Vec<String> {
        [
            &CoreConstraints2013 as &dyn ConstraintsValidator,
            &CoreConstraints2016,
            &CoreConstraints2020,
        ]
        .iter()
        .flat_map(|v| v.validate_cpl(cpl))
        .map(|i| i.code)
        .filter(|c| c.contains("Signature") || c.contains("Signer"))
        .collect()
    }

    #[test]
    fn a_signed_cpl_verifies() {
        assert_eq!(codes(&cpl(&signer_and_signature())), Vec::<String>::new());
        assert_eq!(codes(&cpl("")), Vec::<String>::new());
    }

    #[test]
    fn findings_name_their_edition() {
        // Changed after signing: the ST 2067-3 rule, in the edition each
        // validator checks.
        let mut c = cpl(&signer_and_signature());
        let xml = c
            .source_xml
            .take()
            .unwrap()
            .replace(">Signed<", ">Changed<");
        let c = crate::cpl::parse_cpl(&xml).unwrap();
        let found = codes(&c);
        assert_eq!(found.len(), 3, "{found:?}");
        for code in &found {
            assert!(
                code.starts_with("ST2067-3:") && code.ends_with(":6.1.18/SignatureDigestMismatch"),
                "{found:?}"
            );
        }
        // A SHA-1 digest, signed and verified, breaks the ST 2067-2 §6.9
        // form in each edition.
        let s = format!("{}{}", signer(), signature(SHA1, RSA_SHA256, &key_info()));
        assert_eq!(
            codes(&cpl(&s)),
            [
                "ST2067-2:2013:6.9/SignatureDigestMethod",
                "ST2067-2:2016:6.9/SignatureDigestMethod",
                "ST2067-2:2020:6.9/SignatureDigestMethod"
            ]
        );
        // Without the root certificate: the chain.
        let ki = format!(
            "<ds:KeyInfo>{}</ds:KeyInfo>",
            x509_data(&root_dn(), SIGNER_SERIAL, Some(SIGNER_CERT))
        );
        let s = format!("{}{}", signer(), signature(SHA256, RSA_SHA256, &ki));
        assert_eq!(
            codes(&cpl(&s)),
            [
                "ST2067-2:2013:6.9/SignatureChainIncomplete",
                "ST2067-2:2016:6.9/SignatureChainIncomplete",
                "ST2067-2:2020:6.9/SignatureChainIncomplete"
            ]
        );
    }

    /// An X509IssuerName that names the right issuer, with spaces after
    /// its commas: a Warning in each edition, and nothing else.
    #[test]
    fn issuer_name_not_in_strict_form() {
        let loose = format!(
            "<Signer>{}</Signer>{}",
            x509_data(&root_dn().replace(',', ", "), SIGNER_SERIAL, None),
            signature(SHA256, RSA_SHA256, &key_info())
        );
        let c = cpl(&loose);
        let found: Vec<(String, crate::diagnostics::Severity)> = [
            &CoreConstraints2013 as &dyn ConstraintsValidator,
            &CoreConstraints2016,
            &CoreConstraints2020,
        ]
        .iter()
        .flat_map(|v| v.validate_cpl(&c))
        .filter(|i| i.code.contains("Signature") || i.code.contains("Signer"))
        .map(|i| (i.code, i.severity))
        .collect();
        let w = crate::diagnostics::Severity::Warning;
        assert_eq!(
            found,
            [
                (
                    "ST2067-2:2013:6.9/SignatureIssuerNameNotStrict".to_string(),
                    w
                ),
                (
                    "ST2067-2:2016:6.9/SignatureIssuerNameNotStrict".to_string(),
                    w
                ),
                (
                    "ST2067-2:2020:6.9/SignatureIssuerNameNotStrict".to_string(),
                    w
                ),
            ]
        );
    }

    /// The rules of every finding the three core-constraints validators
    /// report on `cpl`.
    fn rules(cpl: &super::CompositionPlaylist) -> Vec<String> {
        [
            &CoreConstraints2013 as &dyn ConstraintsValidator,
            &CoreConstraints2016,
            &CoreConstraints2020,
        ]
        .iter()
        .flat_map(|v| v.validate_cpl(cpl))
        .map(|i| i.rule.0)
        .collect()
    }

    /// Each way a CPL Signature or Signer can be wrong, signed where the
    /// case needs it, is reported under its rule; the well-formed signed
    /// CPL reports none of them.
    #[test]
    fn signature_and_signer_faults_are_reported_under_their_rule() {
        let sig = |key_info: &str| signature(SHA256, RSA_SHA256, key_info);
        let good = sig(&key_info());
        let not_rfc2253 = format!(
            "<Signer>{}</Signer>",
            x509_data("no equals sign", SIGNER_SERIAL, None)
        );
        let names_root = format!(
            "<Signer>{}</Signer>",
            x509_data(&root_dn(), ROOT_SERIAL, None)
        );
        let wrong_serial = format!(
            "<ds:KeyInfo>{}{}</ds:KeyInfo>",
            x509_data(&root_dn(), "999", Some(SIGNER_CERT)),
            x509_data(&root_dn(), ROOT_SERIAL, Some(ROOT_CERT))
        );
        let cases: Vec<(&str, String)> = vec![
            (
                "ST2067-2/SignatureKeyInfoMissing",
                format!("{}{}", signer(), sig("")),
            ),
            (
                "ST2067-2/SignatureX509Data",
                format!(
                    "{}{}",
                    signer(),
                    sig("<ds:KeyInfo><ds:KeyName>k</ds:KeyName></ds:KeyInfo>")
                ),
            ),
            (
                "ST2067-2/SignatureMethod",
                format!("{}{}", signer(), signature(SHA256, RSA_SHA1, &key_info())),
            ),
            (
                "ST2067-2/SignatureTransform",
                format!(
                    "{}{}",
                    signer(),
                    good.replace(
                        "</ds:Transforms>",
                        &format!("<ds:Transform Algorithm=\"{C14N}\"/></ds:Transforms>")
                    )
                ),
            ),
            (
                "ST2067-2/SignatureCanonicalizationMethod",
                format!(
                    "{}{}",
                    signer(),
                    good.replace(C14N, "http://www.w3.org/2001/10/xml-exc-c14n#")
                ),
            ),
            (
                "ST2067-2/SignatureNotEnveloped",
                format!(
                    "{}{}",
                    signer(),
                    good.replace("<ds:Reference URI=\"\">", "<ds:Reference URI=\"#x\">")
                ),
            ),
            (
                "ST2067-2/SignatureIssuerSerialMismatch",
                format!("{}{}", signer(), sig(&wrong_serial)),
            ),
            (
                "ST2067-2/SignatureIssuerName",
                format!("{not_rfc2253}{good}"),
            ),
            (
                "ST2067-3/SignerNotSigningCertificate",
                format!("{names_root}{good}"),
            ),
            (
                "ST2067-3/SignerX509Data",
                format!("<Signer><ds:KeyName>k</ds:KeyName></Signer>{good}"),
            ),
            ("ST2067-3/SignerWithoutSignature", signer()),
            ("ST2067-3/SignatureWithoutSigner", good.clone()),
        ];
        let clean = rules(&cpl(&signer_and_signature()));
        for (rule, s) in cases {
            assert!(!clean.iter().any(|r| r == rule), "{rule} on the signed CPL");
            let found = rules(&cpl(&s));
            assert!(found.iter().any(|r| r == rule), "{rule}: {found:?}");
        }
        // SignedInfo changed after signing: the signature value no longer
        // verifies, the document digest still does.
        let mut c = cpl(&signer_and_signature());
        let xml = c.source_xml.take().unwrap().replacen(
            "<ds:SignedInfo>\n  <ds:Canon",
            "<ds:SignedInfo>\n   <ds:Canon",
            1,
        );
        let found = rules(&crate::cpl::parse_cpl(&xml).unwrap());
        assert!(
            found.iter().any(|r| r == "ST2067-3/SignatureValueInvalid"),
            "{found:?}"
        );
    }
}
