//! ST 429-8:2007 checks on the form of a Packing List document: Signer and
//! Signature (§5.9, §5.10), asset Type (§6.5) and, with the CPLs of the
//! package, the completeness of a Packing List without GroupId (§5.7).
//! The signature itself is not verified.

use std::collections::HashMap;

use crate::assetmap::{ImfUuid, PackingList};
use crate::catalogue::st429_8::{self, St429_8Edition};
use crate::cpl::CompositionPlaylist;
use crate::diagnostics::rule::Rule;
use crate::diagnostics::ValidationIssue;
use crate::dsig::DsigForm;

const SHA1: &str = "http://www.w3.org/2000/09/xmldsig#sha1";
const ENVELOPED: &str = "http://www.w3.org/2000/09/xmldsig#enveloped-signature";
const C14N: &str = "http://www.w3.org/TR/2001/REC-xml-c14n-20010315";
const RSA_SHA256: &str = "http://www.w3.org/2001/04/xmldsig-more#rsa-sha256";

/// The §5.9/§5.10 and §6.5 findings for the Packing List `pkl` with
/// source `xml` (an ST 429-8 Packing List), at `path`.
pub(crate) fn issues(xml: &str, pkl: &PackingList, path: &str) -> Vec<ValidationIssue> {
    let name = crate::diagnostics::short_name(path);
    let mut out = Vec::new();
    let mut add = |rule: &'static Rule<St429_8Edition>, message: String, detail: String| {
        let mut issue = ValidationIssue::from_rule(rule, St429_8Edition::V2007, message)
            .with_file(path)
            .with_context("pkl_id", pkl.id.to_string());
        if !detail.is_empty() {
            issue = issue.with_detail(detail);
        }
        out.push(issue);
    };
    signature_issues(&crate::dsig::read(xml), &name, &mut add);
    for asset in &pkl.asset_list.assets {
        let ty = asset.mime_type.to_string();
        if !is_mime_type(&ty) {
            add(
                &st429_8::TypeNotMime,
                format!("An asset of Packing List '{name}' has a Type that is not a MIME type."),
                format!("Asset Id {}: Type '{ty}'", asset.id),
            );
        }
    }
    out
}

fn signature_issues(
    f: &DsigForm,
    name: &str,
    add: &mut impl FnMut(&'static Rule<St429_8Edition>, String, String),
) {
    let algo = |a: &Option<String>| a.clone().unwrap_or_else(|| "none".into());
    if f.signer && !f.signature {
        add(
            &st429_8::SignerWithoutSignature,
            format!("Packing List '{name}' has a Signer but no Signature."),
            String::new(),
        );
    }
    if f.signature && !f.signer {
        add(
            &st429_8::SignatureWithoutSigner,
            format!("Packing List '{name}' has a Signature but no Signer."),
            String::new(),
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
        );
    }
    if !f.signature {
        return;
    }
    if !f.key_info {
        add(
            &st429_8::SignatureKeyInfoMissing,
            format!("The Signature of Packing List '{name}' has no KeyInfo."),
            String::new(),
        );
    }
    let bad_uris: Vec<String> = f
        .references
        .iter()
        .filter(|r| r.uri.as_deref() != Some(""))
        .map(|r| match &r.uri {
            Some(u) => format!("URI '{u}'"),
            None => "no URI attribute".into(),
        })
        .collect();
    if f.object || !bad_uris.is_empty() {
        let mut why = bad_uris
            .iter()
            .map(|u| format!("a Reference with {u}"))
            .collect::<Vec<_>>();
        if f.object {
            why.insert(0, "an Object element".into());
        }
        add(
            &st429_8::SignatureNotEnveloped,
            format!("The Signature of Packing List '{name}' is not an enveloped signature."),
            format!(
                "It has {}; an Object element is not allowed and the Reference URI shall be \"\"",
                why.join(", ")
            ),
        );
    }
    for r in &f.references {
        if !matches!(r.digest_methods.as_slice(), [Some(a)] if a == SHA1) {
            add(
                &st429_8::SignatureDigestMethod,
                format!("The Signature of Packing List '{name}' does not use the SHA-1 digest."),
                format!(
                    "Reference DigestMethod: {}; expected one, {SHA1}",
                    list(&r.digest_methods, algo)
                ),
            );
        }
        if !matches!(r.transforms.as_slice(), [Some(a)] if a == ENVELOPED) {
            add(
                &st429_8::SignatureTransform,
                format!(
                    "The Signature of Packing List '{name}' does not have the single \
                     enveloped-signature transform."
                ),
                format!(
                    "Reference Transform: {}; expected one, {ENVELOPED}",
                    list(&r.transforms, algo)
                ),
            );
        }
    }
    if f.canonicalization
        .iter()
        .any(|a| a.as_deref() != Some(C14N))
    {
        add(
            &st429_8::SignatureCanonicalizationMethod,
            format!("The Signature of Packing List '{name}' uses another canonicalization."),
            format!(
                "CanonicalizationMethod: {}; expected {C14N}",
                list(&f.canonicalization, algo)
            ),
        );
    }
    if f.signature_method
        .iter()
        .any(|a| a.as_deref() != Some(RSA_SHA256))
    {
        add(
            &st429_8::SignatureMethod,
            format!("The Signature of Packing List '{name}' does not use RSA-SHA256."),
            format!(
                "SignatureMethod: {}; expected {RSA_SHA256}",
                list(&f.signature_method, algo)
            ),
        );
    }
    // A missing KeyInfo is one cause, reported above.
    if f.key_info
        && f.uses_x509()
        && (f.key_info_x509.is_empty()
            || f.key_info_x509
                .iter()
                .any(|x| x.issuer_serials != 1 || x.certificates != 1))
    {
        add(
            &st429_8::SignatureX509Data,
            format!(
                "The KeyInfo of Packing List '{name}' does not carry its certificates as \
                 required."
            ),
            format!(
                "KeyInfo holds {} X509Data element(s); each shall hold one X509IssuerSerial \
                 and one X509Certificate",
                f.key_info_x509.len()
            ),
        );
    }
}

fn list(values: &[Option<String>], f: impl Fn(&Option<String>) -> String) -> String {
    if values.is_empty() {
        return "none".into();
    }
    values.iter().map(f).collect::<Vec<_>>().join(", ")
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

/// §5.7: a Packing List without GroupId should hold a complete set of
/// assets. Reported for each CPL it holds that uses a Track File it does
/// not hold.
pub(crate) fn incomplete_without_group_id(
    pkl: &PackingList,
    cpls: &HashMap<ImfUuid, CompositionPlaylist>,
) -> Vec<ValidationIssue> {
    if pkl.group_id.is_some() {
        return Vec::new();
    }
    let held: std::collections::HashSet<ImfUuid> =
        pkl.asset_list.assets.iter().map(|a| a.id).collect();
    let mut out = Vec::new();
    let mut ids: Vec<&ImfUuid> = cpls.keys().filter(|id| held.contains(id)).collect();
    ids.sort_by_key(|id| id.to_string());
    for id in ids {
        let cpl = &cpls[id];
        let mut missing: Vec<String> = cpl
            .segment_list
            .segments
            .iter()
            .flat_map(|s| s.sequence_list.referenced_track_file_ids())
            .filter(|t| !held.contains(t))
            .map(|t| t.to_string())
            .collect();
        missing.sort();
        missing.dedup();
        if missing.is_empty() {
            continue;
        }
        out.push(
            ValidationIssue::from_rule(
                &st429_8::IncompleteWithoutGroupId,
                St429_8Edition::V2007,
                "A Packing List without GroupId does not hold every Track File its CPL uses.",
            )
            .with_detail(format!(
                "Packing List {}, CPL {}: Track File(s) {} are not in the Packing List",
                pkl.id,
                cpl.id,
                missing.join(", ")
            ))
            .with_context("pkl_id", pkl.id.to_string()),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::Imferno;

    const PKL_ID: &str = "urn:uuid:00000000-0000-0000-0000-0000000000a1";

    /// A one-asset ST 429-8 Packing List with `extra` after the AssetList
    /// and the asset Type `ty`, loaded in a package; the 429-8 findings.
    fn pkl_findings(ty: &str, extra: &str) -> Vec<String> {
        let pkl = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
            <PackingList xmlns="http://www.smpte-ra.org/schemas/429-8/2007/PKL" xmlns:ds="http://www.w3.org/2000/09/xmldsig#">
              <Id>{PKL_ID}</Id>
              <IssueDate>2024-01-01T00:00:00+00:00</IssueDate>
              <Issuer>t</Issuer><Creator>t</Creator>
              <AssetList><Asset>
                <Id>urn:uuid:00000000-0000-0000-0000-0000000000b1</Id>
                <Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash><Size>1</Size><Type>{ty}</Type>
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
            .map(|i| i.code.clone())
            .filter(|c| c.starts_with("ST429-8"))
            .collect()
    }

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

    const CPL_ID: &str = "urn:uuid:00000000-0000-0000-0000-0000000000d1";
    const TRACK_FILE: &str = "urn:uuid:00000000-0000-0000-0000-000000000022";

    fn cpl() -> CompositionPlaylist {
        let xml = format!(
            r#"<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/2067-3/2013" xmlns:cc="http://www.smpte-ra.org/schemas/2067-2/2013" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
            <Id>{CPL_ID}</Id><IssueDate>2024-01-01T00:00:00Z</IssueDate><ContentTitle>T</ContentTitle><EditRate>24 1</EditRate>
            <SegmentList><Segment><Id>urn:uuid:00000000-0000-0000-0000-000000000002</Id>
              <SequenceList><cc:MainImageSequence><Id>urn:uuid:00000000-0000-0000-0000-000000000010</Id>
                <TrackId>urn:uuid:00000000-0000-0000-0000-000000000011</TrackId>
                <ResourceList><Resource xsi:type="TrackFileResourceType"><Id>urn:uuid:00000000-0000-0000-0000-000000000020</Id>
                  <IntrinsicDuration>24</IntrinsicDuration><SourceEncoding>urn:uuid:00000000-0000-0000-0000-000000000021</SourceEncoding>
                  <TrackFileId>{TRACK_FILE}</TrackFileId></Resource></ResourceList>
              </cc:MainImageSequence></SequenceList></Segment></SegmentList></CompositionPlaylist>"#
        );
        crate::cpl::parse_cpl(&xml).unwrap()
    }

    fn pkl(group: &str, assets: &[&str]) -> PackingList {
        let assets: String = assets
            .iter()
            .map(|id| format!("<Asset><Id>{id}</Id><Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash><Size>1</Size><Type>text/xml</Type></Asset>"))
            .collect();
        crate::assetmap::parse_pkl(&format!(
            r#"<PackingList xmlns="http://www.smpte-ra.org/schemas/429-8/2007/PKL"><Id>{PKL_ID}</Id>
            <IssueDate>2024-01-01T00:00:00+00:00</IssueDate>{group}<AssetList>{assets}</AssetList></PackingList>"#
        ))
        .unwrap()
    }

    #[test]
    fn packing_list_without_group_id_holds_its_track_files() {
        let cpl = cpl();
        let cpls = HashMap::from([(cpl.id, cpl)]);
        let codes = |p: &PackingList| -> Vec<String> {
            incomplete_without_group_id(p, &cpls)
                .into_iter()
                .map(|i| i.code)
                .collect()
        };
        assert_eq!(
            codes(&pkl("", &[CPL_ID])),
            ["ST429-8:2007:5.7/IncompleteWithoutGroupId"]
        );
        assert!(codes(&pkl("", &[CPL_ID, TRACK_FILE])).is_empty());
        let group = "<GroupId>urn:uuid:00000000-0000-0000-0000-0000000000e1</GroupId>";
        assert!(codes(&pkl(group, &[CPL_ID])).is_empty());
        // A CPL the Packing List does not hold is not its concern.
        assert!(codes(&pkl("", &[TRACK_FILE])).is_empty());
    }
}
