//! ST 429-8:2007 checks on the form of a Packing List document: Signer and
//! Signature (§5.9, §5.10) and asset Type (§6.5). They apply to the
//! Packing List of every IMF edition: ST 2067-2:2013 uses ST 429-8 as it is
//! (§7.1), and the IMF Packing List of 2016 (Annex K) and 2020 (Annex J) is
//! an ST 429-8 Packing List with another namespace, Asset schema and Hash
//! algorithm, which leave Signer, Signature and the text of §6.5 as they
//! are. The signature is verified (see [`crate::dsig::verify`]).

use crate::assetmap::{PackingList, PklNamespace};
use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::st429_8::{self, St429_8Edition};
use crate::diagnostics::rule::Rule;
use crate::diagnostics::ValidationIssue;
use crate::dsig::profile::Scope;
use crate::dsig::verify::{self, Finding, SHA1};
use crate::dsig::{DsigForm, FormKind};

/// Where an IMF Packing List in namespace `ns` takes the ST 429-8 form
/// from, or `None` for a namespace that is not an IMF Packing List.
fn imf_pkl_clause(ns: &PklNamespace) -> Option<&'static str> {
    match ns {
        PklNamespace::Dci429_8 => Some("ST 2067-2:2013 §7.1"),
        PklNamespace::Smpte2067_2_2016Pkl => Some("ST 2067-2:2016 Annex K, ST 2067-2:2020 Annex J"),
        _ => None,
    }
}

/// The §5.9/§5.10 and §6.5 findings for the Packing List `pkl` with
/// source `xml`, at `path`: none for a namespace that is not an IMF
/// Packing List. Each finding names, in the `pkl_form_of` context, the
/// ST 2067-2 clause that makes the Packing List an ST 429-8 one.
pub(crate) fn issues(xml: &str, pkl: &PackingList, path: &str) -> Vec<ValidationIssue> {
    let Some(form_of) = imf_pkl_clause(&pkl.namespace) else {
        return Vec::new();
    };
    let name = crate::diagnostics::short_name(path);
    let mut out = Vec::new();
    let form = crate::dsig::read(xml);
    if form.too_deep {
        out.push(
            ValidationIssue::from_rule(
                &imferno::SignatureNotValidated,
                ImfernoEdition::Current,
                format!("Skipped checking the Signer and Signature of Packing List '{name}'."),
            )
            .with_detail(format!(
                "Its elements nest deeper than {} levels",
                crate::dsig::MAX_DEPTH
            ))
            .with_file(path)
            .with_context("pkl_id", pkl.id.to_string()),
        );
    }
    // `at`: the element the finding is about, below the root ("" for
    // none).
    let mut add =
        |rule: &'static Rule<St429_8Edition>, message: String, detail: String, at: String| {
            let mut issue = ValidationIssue::from_rule(rule, St429_8Edition::V2007, message)
                .with_file(path)
                .with_context("pkl_id", pkl.id.to_string())
                .with_context("pkl_form_of", form_of);
            if !detail.is_empty() {
                issue = issue.with_detail(detail);
            }
            if !at.is_empty() {
                issue = issue.with_path(format!("PackingList/{at}"));
            }
            out.push(issue);
        };
    let mut not_verified = Vec::new();
    let mut profile = Vec::new();
    if !form.too_deep {
        signature_issues(&form, &name, &mut add);
        verification_issues(xml, &form, &name, &mut add, &mut not_verified, &mut profile);
    }
    let mut not_mime = Vec::new();
    for asset in &pkl.asset_list.assets {
        let ty = asset.mime_type.to_string();
        if !is_mime_type(&ty) {
            add(
                &st429_8::TypeNotMime,
                format!("An asset of Packing List '{name}' has a Type that is not a MIME type."),
                format!("Asset Id {}: Type '{ty}'", asset.id),
                String::new(),
            );
            not_mime.push(asset.id);
        }
    }
    // The element each finding is about.
    let mut not_mime = not_mime.into_iter();
    for i in &mut out {
        if i.is(&st429_8::TypeNotMime) {
            if let Some(id) = not_mime.next() {
                i.location.path = Some(format!("PackingList/AssetList/Asset[Id={id}]/Type"));
            }
        } else if i.is(&st429_8::SignerWithoutSignature) {
            i.location.path = Some("PackingList/Signer".into());
        }
    }
    out.extend(profile.into_iter().map(|i| {
        let at = i.location.path.clone().unwrap_or_default();
        i.with_file(path)
            .with_path(format!("PackingList/{at}"))
            .with_context("pkl_id", pkl.id.to_string())
    }));
    if !not_verified.is_empty() {
        out.push(
            ValidationIssue::from_rule(
                &imferno::SignatureNotValidated,
                ImfernoEdition::Current,
                format!("Skipped verifying part of the signature of Packing List '{name}'."),
            )
            .with_detail(not_verified.join("; "))
            .with_file(path)
            .with_context("pkl_id", pkl.id.to_string()),
        );
    }
    out
}

fn signature_issues(
    f: &DsigForm,
    name: &str,
    add: &mut impl FnMut(&'static Rule<St429_8Edition>, String, String, String),
) {
    // Not read to the end: verification reports why.
    if f.unreadable.is_some() {
        return;
    }
    if f.signer && !f.signature {
        add(
            &st429_8::SignerWithoutSignature,
            format!("Packing List '{name}' has a Signer but no Signature."),
            String::new(),
            String::new(),
        );
    }
    if f.signature && !f.signer {
        add(
            &st429_8::SignatureWithoutSigner,
            format!("Packing List '{name}' has a Signature but no Signer."),
            String::new(),
            "Signature".into(),
        );
    }
    if f.signer && f.uses_x509() && !f.signer_has_one_issuer_serial() {
        add(
            &st429_8::SignerX509Data,
            format!("The Signer of Packing List '{name}' does not name one certificate."),
            format!(
                "Signer holds {} X509Data element(s) with {} X509IssuerSerial element(s); \
                 one of each is required when X.509 certificates are used",
                f.signer_x509.len(),
                f.signer_x509
                    .iter()
                    .map(|x| x.issuer_serials)
                    .sum::<usize>()
            ),
            "Signer".into(),
        );
    }
    let of = format!("Packing List '{name}'");
    for finding in crate::dsig::form_findings(f, &of, SHA1, "SHA-1") {
        let rule: &'static Rule<St429_8Edition> = match finding.kind {
            FormKind::KeyInfoMissing => &st429_8::SignatureKeyInfoMissing,
            FormKind::NotEnveloped => &st429_8::SignatureNotEnveloped,
            FormKind::DigestMethod => &st429_8::SignatureDigestMethod,
            FormKind::Transform => &st429_8::SignatureTransform,
            FormKind::CanonicalizationMethod => &st429_8::SignatureCanonicalizationMethod,
            FormKind::SignatureMethod => &st429_8::SignatureMethod,
            FormKind::X509Data => &st429_8::SignatureX509Data,
        };
        add(rule, finding.message, finding.detail, finding.path);
    }
}

/// The findings of verifying the signature of the Packing List `xml`
/// (§5.9, §5.10); what could not be verified goes to `not_verified`.
fn verification_issues(
    xml: &str,
    f: &DsigForm,
    name: &str,
    add: &mut impl FnMut(&'static Rule<St429_8Edition>, String, String, String),
    not_verified: &mut Vec<String>,
    profile: &mut Vec<ValidationIssue>,
) {
    // The form of X509IssuerName is not reported for a Packing List.
    let outcome = verify::verify_all(xml, f, crate::dsig::x509::NameForm::Rfc2253);
    // ST 2067-2 §7.3 (2013), §7.3.2 (2016, 2020): the certificates of the
    // signer's chain conform to ST 430-2. The package's edition is not
    // known yet: the findings are made for each, and the package report
    // keeps those of its own.
    use crate::catalogue::st2067_2::St2067_2Edition;
    for imf in [
        St2067_2Edition::V2013,
        St2067_2Edition::V2016,
        St2067_2Edition::V2020,
    ] {
        match crate::dsig::profile::issues(&outcome, Scope::Chain, imf, "Packing List") {
            Ok(issues) => profile.extend(issues),
            Err(why) => {
                if f.signature && imf == St2067_2Edition::V2013 {
                    not_verified.push(why);
                }
            }
        }
    }
    for finding in outcome.findings {
        let at = finding.path();
        let (rule, message, detail): (&'static Rule<St429_8Edition>, String, String) = match finding
        {
            Finding::DigestMismatch(d) => (
                &st429_8::SignatureDigestMismatch,
                format!("Packing List '{name}' was changed after it was signed."),
                d,
            ),
            Finding::SignatureValueInvalid(d) => (
                &st429_8::SignatureValueInvalid,
                format!("The signature of Packing List '{name}' does not verify."),
                d,
            ),
            Finding::SignerNotSigningCertificate(d) => (
                &st429_8::SignerNotSigningCertificate,
                format!(
                    "The Signer of Packing List '{name}' does not name the certificate that \
                         signed it."
                ),
                d,
            ),
            Finding::ChainIncomplete(d, _) => (
                &st429_8::SignatureChainIncomplete,
                format!(
                    "The KeyInfo of Packing List '{name}' does not hold the signer's whole \
                         certificate chain."
                ),
                d,
            ),
            Finding::IssuerSerialMismatch(d, _) => (
                &st429_8::SignatureIssuerSerialMismatch,
                format!(
                    "An X509IssuerSerial of Packing List '{name}' does not name the \
                         certificate next to it."
                ),
                d,
            ),
            // ST 429-8 does not require RFC 2253 names; a name that
            // cannot be read is not compared, which is reported as not
            // verified.
            Finding::IssuerNameNotRfc2253(d, _) => {
                not_verified.push(format!("an issuer name could not be read ({d})"));
                continue;
            }
            // Nor how an RFC 2253 name is written.
            Finding::IssuerNameNotStrict(..) => continue,
            Finding::NotVerified(d) => {
                not_verified.push(d);
                continue;
            }
        };
        add(rule, message, detail, at);
    }
}

/// Whether `s` is a MIME type string: `type "/" subtype *(";" parameter)`
/// with `parameter := attribute "=" value` and `value := token /
/// quoted-string` (RFC 2045 §5.1), linear white space allowed around the
/// separators of parameters.
pub(crate) fn is_mime_type(s: &str) -> bool {
    fn is_token(t: &str) -> bool {
        !t.is_empty()
            && t.bytes().all(|b| {
                b.is_ascii() && b > b' ' && b != 0x7f && !b"()<>@,;:\\\"/[]?=".contains(&b)
            })
    }
    fn is_quoted(v: &str) -> bool {
        let Some(inner) = v.strip_prefix('"').and_then(|v| v.strip_suffix('"')) else {
            return false;
        };
        let mut escaped = false;
        for c in inner.chars() {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"' | '\r') => return false,
                _ => {}
            }
        }
        !escaped
    }
    // Split on ';' outside quoted strings.
    let mut parts = Vec::new();
    let (mut start, mut quoted, mut escaped) = (0, false, false);
    for (i, c) in s.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            ';' if !quoted => {
                parts.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&s[start..]);
    let mut parts = parts.into_iter();
    let Some((ty, sub)) = parts.next().and_then(|t| t.trim().split_once('/')) else {
        return false;
    };
    is_token(ty)
        && is_token(sub)
        && parts.all(|p| {
            p.trim().split_once('=').is_some_and(|(a, v)| {
                is_token(a.trim()) && (is_token(v.trim()) || is_quoted(v.trim()))
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsig::verify::{C14N, ENVELOPED, RSA_SHA256};
    use crate::package::Imferno;
    use std::collections::HashMap;

    const PKL_ID: &str = "urn:uuid:00000000-0000-0000-0000-0000000000a1";

    const NS_429_8: &str = "http://www.smpte-ra.org/schemas/429-8/2007/PKL";
    const NS_2016: &str = "http://www.smpte-ra.org/schemas/2067-2/2016/PKL";

    /// A one-asset ST 429-8 Packing List with `extra` after the AssetList
    /// and the asset Type `ty`, loaded in a package; the 429-8 findings.
    fn pkl_findings(ty: &str, extra: &str) -> Vec<String> {
        pkl_findings_in(NS_429_8, ty, extra)
    }

    /// As [`pkl_findings`], in the Packing List namespace `ns`; also the
    /// SignatureNotValidated notices.
    fn pkl_findings_in(ns: &str, ty: &str, extra: &str) -> Vec<String> {
        let hash_algorithm = if ns == NS_2016 {
            r#"<HashAlgorithm Algorithm="http://www.w3.org/2000/09/xmldsig#sha1"/>"#
        } else {
            ""
        };
        let pkl = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
            <PackingList xmlns="{ns}" xmlns:ds="http://www.w3.org/2000/09/xmldsig#">
              <Id>{PKL_ID}</Id>
              <IssueDate>2024-01-01T00:00:00+00:00</IssueDate>
              <Issuer>t</Issuer><Creator>t</Creator>
              <AssetList><Asset>
                <Id>urn:uuid:00000000-0000-0000-0000-0000000000b1</Id>
                <Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash><Size>1</Size><Type>{ty}</Type>{hash_algorithm}
              </Asset></AssetList>{extra}
            </PackingList>"#
        );
        let am = format!(
            r#"<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
              <Id>urn:uuid:00000000-0000-0000-0000-0000000000c1</Id>
              <VolumeCount>1</VolumeCount><IssueDate>2024-01-01T00:00:00+00:00</IssueDate><Issuer>t</Issuer>
              <AssetList><Asset><Id>{PKL_ID}</Id><PackingList>true</PackingList>
                <ChunkList><Chunk><Path>PKL.xml</Path></Chunk></ChunkList></Asset></AssetList>
            </AssetMap>"#
        );
        let files = HashMap::from([
            ("ASSETMAP.xml".to_string(), am),
            ("PKL.xml".to_string(), pkl),
        ]);
        let package = Imferno::parse(files).expect("package loads");
        package
            .parse_issues
            .iter()
            // The signatures of these tests are not real: their form is
            // what is tested, not whether they verify.
            .filter(|i| !i.message.starts_with("Skipped verifying"))
            .map(|i| i.code.clone())
            .filter(|c| c.starts_with("ST429-8") || c.ends_with("/SignatureNotValidated"))
            .filter(|c| !VERIFICATION.iter().any(|v| c.ends_with(v)))
            .collect()
    }

    /// The rules of verifying a signature.
    const VERIFICATION: &[&str] = &[
        "/SignatureDigestMismatch",
        "/SignatureValueInvalid",
        "/SignatureChainIncomplete",
        "/SignatureIssuerSerialMismatch",
        "/SignerNotSigningCertificate",
    ];

    const SIGNER: &str = "<Signer><ds:X509Data><ds:X509IssuerSerial><ds:X509IssuerName>CN=a</ds:X509IssuerName><ds:X509SerialNumber>1</ds:X509SerialNumber></ds:X509IssuerSerial></ds:X509Data></Signer>";

    fn signature(c14n: &str, method: &str, reference: &str, key_info: &str) -> String {
        format!(
            r#"<ds:Signature><ds:SignedInfo>
              <ds:CanonicalizationMethod Algorithm="{c14n}"/>
              <ds:SignatureMethod Algorithm="{method}"/>
              {reference}
            </ds:SignedInfo><ds:SignatureValue>AA==</ds:SignatureValue>{key_info}</ds:Signature>"#
        )
    }

    fn reference(uri: &str, transforms: &str, digest: &str) -> String {
        format!(
            r#"<ds:Reference {uri}><ds:Transforms>{transforms}</ds:Transforms>{digest}<ds:DigestValue>AA==</ds:DigestValue></ds:Reference>"#
        )
    }

    fn transform(a: &str) -> String {
        format!(r#"<ds:Transform Algorithm="{a}"/>"#)
    }

    fn digest(a: &str) -> String {
        format!(r#"<ds:DigestMethod Algorithm="{a}"/>"#)
    }

    const KEY_INFO: &str = "<ds:KeyInfo><ds:X509Data><ds:X509IssuerSerial/><ds:X509Certificate>AA==</ds:X509Certificate></ds:X509Data></ds:KeyInfo>";

    fn good_signature() -> String {
        signature(
            C14N,
            RSA_SHA256,
            &reference(r#"URI="""#, &transform(ENVELOPED), &digest(SHA1)),
            KEY_INFO,
        )
    }

    fn has(codes: &[String], code: &str) -> bool {
        codes.iter().any(|c| c == code)
    }

    /// The Packing List signed by make-signed.sh verifies; changed, it
    /// does not.
    #[test]
    fn packing_list_signatures_are_verified() {
        let xml = include_str!("../../tests/fixtures/dsig/signed-pkl.xml");
        let codes = |xml: &str| {
            let pkl = crate::assetmap::parse_pkl(xml).expect("PKL parses");
            issues(xml, &pkl, "PKL.xml")
                .into_iter()
                .map(|i| i.code)
                .collect::<Vec<_>>()
        };
        assert_eq!(codes(xml), Vec::<String>::new());
        assert_eq!(
            codes(&xml.replace("<Size>1</Size>", "<Size>2</Size>")),
            ["ST429-8:2007:5.10/SignatureDigestMismatch"]
        );
        assert_eq!(
            codes(&xml.replace("<ds:SignatureValue>", "<ds:SignatureValue>AAAA")),
            ["ST429-8:2007:5.10/SignatureValueInvalid"]
        );
    }

    /// A Signature outside the XML Signature namespace is no signature:
    /// the Signer has none, and nothing is reported as changed.
    #[test]
    fn a_signature_outside_the_dsig_namespace_is_not_verified() {
        let xml = include_str!("../../tests/fixtures/dsig/signed-pkl.xml")
            .replace("<ds:Signature>", "<Signature xmlns=\"urn:other\">")
            .replace("</ds:Signature>", "</Signature>");
        let pkl = crate::assetmap::parse_pkl(&xml).expect("PKL parses");
        let found = issues(&xml, &pkl, "PKL.xml");
        let codes: Vec<&str> = found.iter().map(|i| i.code.as_str()).collect();
        assert_eq!(
            codes,
            [
                "ST429-8:2007:5.9/SignerWithoutSignature",
                "IMFERNO:Package/SignatureNotValidated"
            ]
        );
        assert!(found[1]
            .detail
            .as_deref()
            .is_some_and(|d| d.contains("Signature is not in the XML Signature namespace")));
    }

    /// The certificates of the signer's chain are checked against ST 430-2
    /// once per ST 2067-2 edition, each with its clause and the ST 430-2
    /// edition it references.
    #[test]
    fn the_signer_chain_is_checked_against_st_430_2() {
        use crate::dsig::test_signing::*;
        let serial = cert(BAD_KEY_CERT).serial();
        let unsigned = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<PackingList xmlns="{NS_2016}" xmlns:ds="http://www.w3.org/2000/09/xmldsig#">
  <Id>{PKL_ID}</Id><IssueDate>2024-01-01T00:00:00+00:00</IssueDate><Issuer>t</Issuer><Creator>t</Creator>
  <AssetList><Asset><Id>urn:uuid:00000000-0000-0000-0000-0000000000b1</Id><Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash><Size>1</Size><Type>text/xml</Type><HashAlgorithm Algorithm="http://www.w3.org/2000/09/xmldsig#sha1"/></Asset></AssetList>
  <Signer>{}</Signer>{}
</PackingList>"#,
            x509_data(&root_dn(), &serial, None),
            signature(
                SHA1,
                RSA_SHA256,
                &format!(
                    "<ds:KeyInfo>{}{}</ds:KeyInfo>",
                    x509_data(&root_dn(), &serial, Some(BAD_KEY_CERT)),
                    x509_data(&root_dn(), ROOT_SERIAL, Some(ROOT_CERT))
                )
            )
        );
        let xml = sign(&unsigned);
        let pkl = crate::assetmap::parse_pkl(&xml).expect("PKL parses");
        let key: Vec<(String, String, String)> = issues(&xml, &pkl, "PKL.xml")
            .into_iter()
            .filter(|i| i.code.ends_with("/CertificatePublicKey"))
            .map(|i| {
                (
                    i.code,
                    i.context["certificate_profile_of"].clone(),
                    i.context[crate::dsig::profile::FOR_EDITION].clone(),
                )
            })
            .collect();
        let row =
            |code: &str, of: &str, ed: &str| (code.to_string(), of.to_string(), ed.to_string());
        assert_eq!(
            key,
            [
                row(
                    "ST430-2:2006:5.2/CertificatePublicKey",
                    "ST 2067-2:2013 §7.3",
                    "2013"
                ),
                row(
                    "ST430-2:2006:5.2/CertificatePublicKey",
                    "ST 2067-2:2016 §7.3.2",
                    "2016"
                ),
                row(
                    "ST430-2:2017:5.2/CertificatePublicKey",
                    "ST 2067-2:2020 §7.3.2",
                    "2020"
                ),
            ]
        );
    }

    /// A signed Packing List whose Signer or KeyInfo does not name the
    /// signing certificate and its chain is reported under the rule of
    /// each fault; with the usual Signer and KeyInfo nothing is.
    #[test]
    fn signer_and_key_info_faults_are_reported_under_their_rule() {
        use crate::dsig::test_signing::*;
        let signed = |signer: &str, key_info: &str| {
            let xml = sign(&format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<PackingList xmlns="{NS_429_8}" xmlns:ds="http://www.w3.org/2000/09/xmldsig#">
  <Id>{PKL_ID}</Id><IssueDate>2024-01-01T00:00:00+00:00</IssueDate><Issuer>t</Issuer><Creator>t</Creator>
  <AssetList><Asset><Id>urn:uuid:00000000-0000-0000-0000-0000000000b1</Id><Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash><Size>1</Size><Type>text/xml</Type></Asset></AssetList>
  {signer}{}
</PackingList>"#,
                signature(SHA256, RSA_SHA256, key_info)
            ));
            let pkl = crate::assetmap::parse_pkl(&xml).expect("PKL parses");
            issues(&xml, &pkl, "PKL.xml")
                .into_iter()
                .map(|i| i.rule.0)
                .collect::<Vec<_>>()
        };
        let clean = signed(&signer(), &key_info());
        let cases = [
            (
                "ST429-8/SignatureChainIncomplete",
                signer(),
                format!(
                    "<ds:KeyInfo>{}</ds:KeyInfo>",
                    x509_data(&root_dn(), SIGNER_SERIAL, Some(SIGNER_CERT))
                ),
            ),
            (
                "ST429-8/SignatureIssuerSerialMismatch",
                signer(),
                format!(
                    "<ds:KeyInfo>{}{}</ds:KeyInfo>",
                    x509_data(&root_dn(), "999", Some(SIGNER_CERT)),
                    x509_data(&root_dn(), ROOT_SERIAL, Some(ROOT_CERT))
                ),
            ),
            (
                "ST429-8/SignerNotSigningCertificate",
                format!(
                    "<Signer>{}</Signer>",
                    x509_data(&root_dn(), ROOT_SERIAL, None)
                ),
                key_info(),
            ),
        ];
        for (rule, signer, key_info) in cases {
            assert!(!clean.iter().any(|r| r == rule), "{rule}: {clean:?}");
            let found = signed(&signer, &key_info);
            assert!(found.iter().any(|r| r == rule), "{rule}: {found:?}");
        }
    }

    #[test]
    fn a_well_formed_signed_packing_list_has_no_findings() {
        let codes = pkl_findings("text/xml", &format!("{SIGNER}{}", good_signature()));
        assert!(codes.is_empty(), "{codes:?}");
        assert!(pkl_findings("application/mxf", "").is_empty());
    }

    #[test]
    fn signer_and_signature_go_together() {
        let codes = pkl_findings("text/xml", SIGNER);
        assert!(
            has(&codes, "ST429-8:2007:5.9/SignerWithoutSignature"),
            "{codes:?}"
        );
        let codes = pkl_findings("text/xml", &good_signature());
        assert!(
            has(&codes, "ST429-8:2007:5.10/SignatureWithoutSigner"),
            "{codes:?}"
        );
    }

    #[test]
    fn signer_names_one_certificate() {
        let two = "<Signer><ds:X509Data><ds:X509IssuerSerial/></ds:X509Data><ds:X509Data><ds:X509IssuerSerial/></ds:X509Data></Signer>";
        let codes = pkl_findings("text/xml", &format!("{two}{}", good_signature()));
        assert!(has(&codes, "ST429-8:2007:5.9/SignerX509Data"), "{codes:?}");
        // Without X.509 the Signer is not constrained.
        let name = "<Signer><ds:KeyName>k</ds:KeyName></Signer>";
        let sig = signature(
            C14N,
            RSA_SHA256,
            &reference(r#"URI="""#, &transform(ENVELOPED), &digest(SHA1)),
            "<ds:KeyInfo><ds:KeyName>k</ds:KeyName></ds:KeyInfo>",
        );
        let codes = pkl_findings("text/xml", &format!("{name}{sig}"));
        assert!(codes.is_empty(), "{codes:?}");
    }

    #[test]
    fn signature_form_constraints() {
        let cases = [
            (
                signature(C14N, RSA_SHA256, &reference(r#"URI="""#, &transform(ENVELOPED), &digest(SHA1)), ""),
                "5.10/SignatureKeyInfoMissing",
            ),
            (
                signature(C14N, RSA_SHA256, &reference(r##"URI="#x""##, &transform(ENVELOPED), &digest(SHA1)), KEY_INFO),
                "5.10/SignatureNotEnveloped",
            ),
            (
                signature(C14N, RSA_SHA256, &reference("", &transform(ENVELOPED), &digest(SHA1)), KEY_INFO),
                "5.10/SignatureNotEnveloped",
            ),
            (
                good_signature().replace("</ds:Signature>", "<ds:Object/></ds:Signature>"),
                "5.10/SignatureNotEnveloped",
            ),
            (
                signature(C14N, RSA_SHA256, &reference(r#"URI="""#, &transform(ENVELOPED), &digest("http://www.w3.org/2001/04/xmlenc#sha256")), KEY_INFO),
                "5.10/SignatureDigestMethod",
            ),
            (
                signature(C14N, RSA_SHA256, &reference(r#"URI="""#, "", &digest(SHA1)), KEY_INFO),
                "5.10/SignatureTransform",
            ),
            (
                signature(C14N, RSA_SHA256, &reference(r#"URI="""#, &format!("{}{}", transform(ENVELOPED), transform(C14N)), &digest(SHA1)), KEY_INFO),
                "5.10/SignatureTransform",
            ),
            (
                signature("http://www.w3.org/2001/10/xml-exc-c14n#", RSA_SHA256, &reference(r#"URI="""#, &transform(ENVELOPED), &digest(SHA1)), KEY_INFO),
                "5.10/SignatureCanonicalizationMethod",
            ),
            (
                signature(C14N, "http://www.w3.org/2000/09/xmldsig#rsa-sha1", &reference(r#"URI="""#, &transform(ENVELOPED), &digest(SHA1)), KEY_INFO),
                "5.10/SignatureMethod",
            ),
            (
                signature(C14N, RSA_SHA256, &reference(r#"URI="""#, &transform(ENVELOPED), &digest(SHA1)), "<ds:KeyInfo><ds:X509Data><ds:X509Certificate>AA==</ds:X509Certificate></ds:X509Data></ds:KeyInfo>"),
                "5.10/SignatureX509Data",
            ),
            (
                signature(C14N, RSA_SHA256, &reference(r#"URI="""#, &transform(ENVELOPED), &digest(SHA1)), "<ds:KeyInfo><ds:KeyName>k</ds:KeyName></ds:KeyInfo>"),
                "5.10/SignatureX509Data",
            ),
        ];
        for (sig, rule) in cases {
            let codes = pkl_findings("text/xml", &format!("{SIGNER}{sig}"));
            assert_eq!(codes, [format!("ST429-8:2007:{rule}")], "{sig}");
        }
    }

    #[test]
    fn asset_type_is_a_mime_type() {
        let codes = pkl_findings("MXF video", "");
        assert_eq!(codes, ["ST429-8:2007:6.5/TypeNotMime"]);
    }

    #[test]
    fn mime_type_syntax() {
        for ok in [
            "text/xml",
            "application/mxf",
            "application/x-smpte-mxf;asdcpKind=Picture",
            "text/xml; charset=\"utf-8\"",
            "application/x-smpte-mxf; asdcpKind=Sound",
        ] {
            assert!(is_mime_type(ok), "{ok}");
        }
        for bad in [
            "",
            "MXF video",
            "text",
            "text/",
            "/xml",
            "text/xml/x",
            "text/xml;",
            "text/xml; charset",
            "text /xml",
            "text/xml; a=\"open",
        ] {
            assert!(!is_mime_type(bad), "{bad}");
        }
    }

    /// The IMF Packing List of 2016/2020 is an ST 429-8 Packing List
    /// (2016 Annex K, 2020 Annex J): the same checks apply.
    #[test]
    fn checks_apply_to_the_2016_packing_list() {
        assert!(pkl_findings_in(NS_2016, "text/xml", "").is_empty());
        let found = pkl_findings_in(NS_2016, "MXF video", SIGNER);
        assert!(
            has(&found, "ST429-8:2007:5.9/SignerWithoutSignature"),
            "{found:?}"
        );
        assert!(has(&found, "ST429-8:2007:6.5/TypeNotMime"), "{found:?}");
        // Another namespace is not an IMF Packing List.
        assert!(pkl_findings_in("urn:other", "MXF video", SIGNER).is_empty());
    }

    /// Elements nested too deep: reading stops quickly and the Signer and
    /// Signature are reported as not validated.
    #[test]
    fn deep_nesting_in_the_signer_is_not_validated() {
        let deep = format!("<Signer>{}", "<x:a xmlns:x=\"urn:x\">".repeat(200_000));
        let start = std::time::Instant::now();
        let xml = format!(r#"<PackingList xmlns="{NS_429_8}"><Id>{PKL_ID}</Id><AssetList/>{deep}"#);
        let pkl = crate::assetmap::parse_pkl(&format!(
            r#"<PackingList xmlns="{NS_429_8}"><Id>{PKL_ID}</Id><IssueDate>2024-01-01T00:00:00+00:00</IssueDate><AssetList><Asset><Id>urn:uuid:00000000-0000-0000-0000-0000000000b1</Id><Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash><Size>1</Size><Type>text/xml</Type></Asset></AssetList></PackingList>"#
        ))
        .unwrap();
        let codes: Vec<String> = issues(&xml, &pkl, "PKL.xml")
            .into_iter()
            .map(|i| i.code)
            .collect();
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
        assert_eq!(codes.len(), 1, "{codes:?}");
        assert!(codes[0].ends_with("/SignatureNotValidated"), "{codes:?}");
    }
}
