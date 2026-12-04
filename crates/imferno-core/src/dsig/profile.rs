//! The ST 430-2 certificate profile of the signer's certificates, as far
//! as the certificates in `KeyInfo` show it (see
//! [`crate::catalogue::st430_2`] for the clauses).
//!
//! Not checked, as the files do not show them: whether the root is
//! trusted, whether a certificate or key was revoked, whether a
//! certificate is valid at some time, a minimum chain length or a desired
//! role (the validation context of ST 430-2 §6.1). Uniqueness of serial
//! numbers and subject names is checked among the certificates of the
//! package's signatures ([`uniqueness_issues`]), not beyond. A certificate
//! that passes is consistent with the profile and with its issuer; that
//! does not make the signer trusted.

use super::verify::Outcome;
use super::x509::{self, Cert};
use x509_cert::der::asn1::UintRef;
use x509_cert::der::{Decode, Tag, Tagged};
use x509_cert::ext::pkix::name::GeneralName;
use x509_cert::ext::pkix::{AuthorityKeyIdentifier, BasicConstraints, KeyUsage};
use x509_cert::name::Name;
use x509_cert::time::Time;

/// The edition of ST 430-2 that applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edition {
    V2006,
    V2017,
}

/// Which certificates the profile applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    /// The certificate that signed (ST 2067-2 §6.10: "the digital
    /// certificate used").
    SigningCertificate,
    /// Every certificate of the signer's chain (ST 2067-2 §7.3, §7.3.2).
    Chain,
}

/// A profile requirement; one rule of [`crate::catalogue::st430_2`] each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    NotVersion3,
    SignatureAlgorithm,
    PublicKey,
    SerialNumber,
    ValidityEncoding,
    RequiredExtensionMissing,
    UnknownCriticalExtension,
    BasicConstraints,
    KeyUsage,
    CaCrlSign,
    SigningCertificateIsCa,
    NameAttributes,
    OrganizationNameMismatch,
    CommonNameRoles,
    DnQualifier,
    AuthorityKeyIdentifier,
    ValidityNotNested,
}

/// A certificate that breaks the profile, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProfileFinding {
    pub kind: Kind,
    pub detail: String,
    /// The number (from 1) of the `KeyInfo` `X509Data` of the certificate.
    pub x509_data: usize,
}

const SHA256_WITH_RSA: &str = "1.2.840.113549.1.1.11";
const BASIC_CONSTRAINTS: &str = "2.5.29.19";
const KEY_USAGE: &str = "2.5.29.15";
const AUTHORITY_KEY_ID: &str = "2.5.29.35";
const SUBJECT_KEY_ID: &str = "2.5.29.14";
const DN_QUALIFIER: &str = "2.5.4.46";
const ORGANIZATION: &str = "2.5.4.10";
const ORGANIZATION_UNIT: &str = "2.5.4.11";
const COMMON_NAME: &str = "2.5.4.3";
const COUNTRY: &str = "2.5.4.6";

/// The profile findings of the certificates `scope` selects from the
/// signer's chain of `o`. `Err` with the reason when the signer's
/// certificate is not known, so nothing was checked.
pub(crate) fn check(o: &Outcome, scope: Scope, ed: Edition) -> Result<Vec<ProfileFinding>, String> {
    if o.chain.is_empty() {
        return Err(format!(
            "the ST 430-2 certificate profile was not checked: {}",
            o.no_chain
                .as_deref()
                .unwrap_or("the signer's certificate is not known")
        ));
    }
    let take = match scope {
        Scope::SigningCertificate => 1,
        Scope::Chain => o.chain.len(),
    };
    let mut out = Vec::new();
    for (pos, &i) in o.chain.iter().enumerate().take(take) {
        let (n, cert) = &o.certs[i];
        let issuer = match o.chain.get(pos + 1) {
            Some(&j) => Some(&o.certs[j].1),
            // The last of the chain: its own issuer when self-signed.
            None if x509::names_equal(cert.issuer(), cert.subject()) => Some(cert),
            None => None,
        };
        let at = format!("certificate '{}' (X509Data {n})", cert.subject_text());
        for (kind, why) in cert_findings(cert, issuer, pos, ed) {
            out.push(ProfileFinding {
                kind,
                detail: format!("{at}: {why}"),
                x509_data: *n,
            });
        }
    }
    Ok(out)
}

/// The findings of `cert` at position `pos` of the chain (0: the signer's
/// certificate), with its issuer's certificate when known. The leaf and
/// CA rules follow the certificate's own CA bit; `pos` says whether it
/// signs a certificate of the chain and how many are below it.
pub(crate) fn cert_findings(
    cert: &Cert,
    issuer: Option<&Cert>,
    pos: usize,
    ed: Edition,
) -> Vec<(Kind, String)> {
    let mut out: Vec<(Kind, String)> = Vec::new();
    let mut add = |k: Kind, why: String| out.push((k, why));
    let tbs = cert.cert.tbs_certificate();

    if tbs.version() != x509_cert::certificate::Version::V3 {
        add(
            Kind::NotVersion3,
            format!("it is an X.509 {:?} certificate", tbs.version()),
        );
    }

    let outer = cert.cert.signature_algorithm().oid.to_string();
    let inner = tbs.signature().oid.to_string();
    if outer != SHA256_WITH_RSA || inner != SHA256_WITH_RSA {
        add(
            Kind::SignatureAlgorithm,
            format!(
                "it is signed with {} (inside the signed part: {}); both shall be \
                 sha256WithRSAEncryption ({SHA256_WITH_RSA})",
                alg_name(&outer),
                alg_name(&inner)
            ),
        );
    }

    if let Some(why) = public_key_problem(cert) {
        add(Kind::PublicKey, why);
    }

    let serial = cert.serial_bytes();
    let magnitude = match serial {
        [0, rest @ ..] => rest,
        s => s,
    };
    if serial.first().is_some_and(|b| b & 0x80 != 0) {
        add(
            Kind::SerialNumber,
            format!("its serial number {} is negative", cert.serial()),
        );
    } else if magnitude.len() > 8 {
        add(
            Kind::SerialNumber,
            format!("its serial number {} is longer than 64 bits", cert.serial()),
        );
    }

    let validity = tbs.validity();
    for (what, t) in [
        ("notBefore", &validity.not_before),
        ("notAfter", &validity.not_after),
    ] {
        let year = t.to_date_time().year();
        let utc = matches!(t, Time::UtcTime(_));
        if utc != (year <= 2049) {
            add(
                Kind::ValidityEncoding,
                format!(
                    "its {what} ({year}) is encoded as {}; dates through 2049 shall be \
                     UTCTime, from 2050 GeneralizedTime",
                    if utc { "UTCTime" } else { "GeneralizedTime" }
                ),
            );
        }
    }

    let exts = tbs.extensions().map(|e| e.as_slice()).unwrap_or(&[]);
    let has = |oid: &str| exts.iter().any(|e| e.extn_id.to_string() == oid);
    let missing: Vec<&str> = [
        (AUTHORITY_KEY_ID, "AuthorityKeyIdentifier"),
        (KEY_USAGE, "KeyUsage"),
        (BASIC_CONSTRAINTS, "BasicConstraints"),
    ]
    .iter()
    .filter(|(oid, _)| !has(oid))
    .map(|(_, name)| *name)
    .collect();
    if !missing.is_empty() {
        add(
            Kind::RequiredExtensionMissing,
            format!("it has no {}", missing.join(", no ")),
        );
    }
    let unknown: Vec<String> = exts
        .iter()
        .filter(|e| e.critical)
        .map(|e| e.extn_id.to_string())
        .filter(|o| {
            ![
                BASIC_CONSTRAINTS,
                KEY_USAGE,
                AUTHORITY_KEY_ID,
                SUBJECT_KEY_ID,
            ]
            .contains(&o.as_str())
        })
        .collect();
    if !unknown.is_empty() {
        add(
            Kind::UnknownCriticalExtension,
            format!(
                "it has critical extension(s) {} that ST 430-2 does not define",
                unknown.join(", ")
            ),
        );
    }

    // Leaf or CA by the certificate's own CA bit (§6.2 rules 5, 6 and 8:
    // a leaf certificate is one whose CA attribute is false); without
    // readable BasicConstraints (reported), by its place in the chain.
    let bc = tbs.get_extension::<BasicConstraints>();
    let ca = match &bc {
        Ok(Some((_, bc))) => bc.ca,
        _ => pos > 0,
    };
    match bc {
        Ok(Some((_, bc))) => {
            if bc.ca {
                match bc.path_len_constraint {
                    None => add(
                        Kind::BasicConstraints,
                        "it has CA true but no PathLenConstraint".into(),
                    ),
                    // Table 1: the most certificate signing certificates
                    // that can appear in the chain below it; those below
                    // it here, the first of the chain not counted, as it
                    // signs the document.
                    Some(p) if pos > 1 && usize::from(p) < pos - 1 => add(
                        Kind::BasicConstraints,
                        format!(
                            "its PathLenConstraint {p} allows fewer than the {} certificate \
                             signing certificate(s) below it in the chain",
                            pos - 1
                        ),
                    ),
                    Some(_) => {}
                }
                if pos == 0 {
                    add(
                        Kind::SigningCertificateIsCa,
                        "it signed the document but is a CA certificate (CA true), not a \
                         leaf certificate"
                            .into(),
                    );
                }
            } else {
                if bc.path_len_constraint.is_some_and(|p| p != 0) {
                    add(
                        Kind::BasicConstraints,
                        format!(
                            "it has CA false with a PathLenConstraint of {}; it shall be absent \
                             or zero",
                            bc.path_len_constraint.unwrap_or(0)
                        ),
                    );
                }
                if pos > 0 {
                    add(
                        Kind::BasicConstraints,
                        "it signs a certificate of the chain but has CA false".into(),
                    );
                }
            }
        }
        Ok(None) => {}
        Err(e) => add(
            Kind::BasicConstraints,
            format!("its BasicConstraints could not be read ({e})"),
        ),
    }

    match tbs.get_extension::<KeyUsage>() {
        Ok(Some((_, ku))) => {
            let problem = if !ca {
                if ku.key_cert_sign() || ku.crl_sign() {
                    Some("it has CA false but keyCertSign or cRLSign".to_string())
                } else {
                    match ed {
                        Edition::V2006 if !(ku.digital_signature() && ku.key_encipherment()) => {
                            Some(
                                "it has CA false but not both digitalSignature and \
                                 keyEncipherment"
                                    .into(),
                            )
                        }
                        Edition::V2017 if !(ku.digital_signature() || ku.key_encipherment()) => {
                            Some(
                                "it has CA false but neither digitalSignature nor \
                                 keyEncipherment"
                                    .into(),
                            )
                        }
                        _ => None,
                    }
                }
            } else {
                let others = ku.digital_signature()
                    || ku.non_repudiation()
                    || ku.key_encipherment()
                    || ku.data_encipherment()
                    || ku.key_agreement()
                    || ku.encipher_only()
                    || ku.decipher_only();
                if !ku.key_cert_sign() {
                    Some("it is a CA certificate but has no keyCertSign".into())
                } else if others {
                    Some(
                        "it is a CA certificate and has flags other than keyCertSign and cRLSign"
                            .into(),
                    )
                } else {
                    if ku.crl_sign() {
                        add(
                            Kind::CaCrlSign,
                            format!(
                                "it is a CA certificate with cRLSign as well as keyCertSign \
                                 (KeyUsage {:?})",
                                ku.0
                            ),
                        );
                    }
                    None
                }
            };
            if let Some(p) = problem {
                add(Kind::KeyUsage, format!("{p} (KeyUsage {:?})", ku.0));
            }
        }
        Ok(None) => {}
        Err(e) => add(
            Kind::KeyUsage,
            format!("its KeyUsage could not be read ({e})"),
        ),
    }

    for (what, name) in [("subject", cert.subject()), ("issuer", cert.issuer())] {
        if let Some(p) = name_problem(name) {
            add(Kind::NameAttributes, format!("its {what} name {p}"));
        }
    }

    let org = |n: &Name| single_text(n, ORGANIZATION);
    if let (Some(s), Some(i)) = (org(cert.subject()), org(cert.issuer())) {
        if s != i {
            add(
                Kind::OrganizationNameMismatch,
                format!("its subject OrganizationName is '{s}', its issuer's '{i}'"),
            );
        }
    }

    if let Some(cn) = single_text(cert.subject(), COMMON_NAME) {
        if let Some(p) = common_name_problem(&cn, !ca) {
            add(Kind::CommonNameRoles, format!("its CommonName '{cn}' {p}"));
        }
    }

    if let Some(q) = single_text(cert.subject(), DN_QUALIFIER) {
        let t = cert.key_thumbprint();
        if q != t {
            add(
                Kind::DnQualifier,
                format!("its subject dnQualifier is {q}, but its key's thumbprint is {t}"),
            );
        }
    }

    if let Some(issuer) = issuer {
        if let Some(q) = single_text(cert.issuer(), DN_QUALIFIER) {
            let t = issuer.key_thumbprint();
            if q != t {
                add(
                    Kind::DnQualifier,
                    format!(
                        "its issuer dnQualifier is {q}, but the thumbprint of the key of its \
                         issuer's certificate is {t}"
                    ),
                );
            }
        }
        if let Some(p) = aki_problem(cert, issuer) {
            add(Kind::AuthorityKeyIdentifier, p);
        }
        let (c, p) = (validity, issuer.cert.tbs_certificate().validity());
        let secs = |t: &Time| t.to_unix_duration();
        if secs(&c.not_before) < secs(&p.not_before) || secs(&c.not_after) > secs(&p.not_after) {
            add(
                Kind::ValidityNotNested,
                format!(
                    "it is valid from {} to {}, its issuer's certificate from {} to {}",
                    c.not_before, c.not_after, p.not_before, p.not_after
                ),
            );
        }
    }
    out
}

fn alg_name(oid: &str) -> String {
    let name = match oid {
        "1.2.840.113549.1.1.5" => "sha1WithRSAEncryption",
        SHA256_WITH_RSA => "sha256WithRSAEncryption",
        "1.2.840.113549.1.1.12" => "sha384WithRSAEncryption",
        "1.2.840.113549.1.1.13" => "sha512WithRSAEncryption",
        "1.2.840.113549.1.1.10" => "RSASSA-PSS",
        _ => return oid.to_string(),
    };
    name.to_string()
}

/// What is wrong with the public key, if anything: not RSA, not 2048
/// bits, or an exponent other than 65537.
fn public_key_problem(cert: &Cert) -> Option<String> {
    let spki = cert.cert.tbs_certificate().subject_public_key_info();
    if spki.algorithm.oid.to_string() != x509::RSA_ENCRYPTION {
        return Some(format!(
            "its public key is not an RSA key (algorithm {})",
            spki.algorithm.oid
        ));
    }
    let Ok(key) =
        rsa::pkcs1::RsaPublicKey::<UintRef<'_>>::from_der(spki.subject_public_key.raw_bytes())
    else {
        return Some("its RSA public key could not be read".into());
    };
    let n = key.modulus.as_bytes();
    let bits = n
        .first()
        .map_or(0, |b| (n.len() - 1) * 8 + (8 - b.leading_zeros() as usize));
    let e = key.public_exponent.as_bytes();
    let mut problems = Vec::new();
    if bits != 2048 {
        problems.push(format!("a {bits}-bit modulus"));
    }
    if e != [1, 0, 1] {
        let value = e.iter().fold(0u128, |acc, &b| {
            acc.saturating_mul(256).saturating_add(b.into())
        });
        problems.push(format!("public exponent {value}"));
    }
    (!problems.is_empty()).then(|| {
        format!(
            "its RSA key has {}; ST 430-2 requires 2048 bits and exponent 65537",
            problems.join(" and ")
        )
    })
}

/// The values of the attributes of `name` with type `oid`.
fn values<'a>(name: &'a Name, oid: &'a str) -> impl Iterator<Item = &'a x509_cert::der::Any> + 'a {
    name.iter_rdn()
        .flat_map(|rdn| rdn.iter())
        .filter(move |atv| atv.oid.to_string() == oid)
        .map(|atv| &atv.value)
}

/// The text of the one attribute of type `oid` of `name`, when there is
/// exactly one and it is a string.
fn single_text(name: &Name, oid: &str) -> Option<String> {
    let mut v = values(name, oid);
    let first = v.next()?;
    if v.next().is_some() {
        return None;
    }
    std::str::from_utf8(first.value()).ok().map(str::to_string)
}

/// What is wrong with the attributes of a subject or issuer name, if
/// anything (ST 430-2 Table 3, §5.3.1 to §5.3.4).
fn name_problem(name: &Name) -> Option<String> {
    let mut problems = Vec::new();
    for (oid, attr) in [
        (DN_QUALIFIER, "dnQualifier"),
        (ORGANIZATION, "OrganizationName"),
        (ORGANIZATION_UNIT, "OrganizationUnitName"),
        (COMMON_NAME, "CommonName"),
    ] {
        let vals: Vec<_> = values(name, oid).collect();
        if vals.len() != 1 {
            problems.push(format!("has {} {attr} attributes, not one", vals.len()));
        }
        if vals.iter().any(|v| v.tag() != Tag::PrintableString) {
            problems.push(format!("has a {attr} that is not a PrintableString"));
        }
    }
    if values(name, COUNTRY).next().is_some() {
        problems.push("has a CountryName".into());
    }
    (!problems.is_empty()).then(|| problems.join(", "))
}

/// What is wrong with a CommonName, if anything (ST 430-2 §5.3.4): the
/// part before the leftmost period is the list of roles, words of the 52
/// letters separated by single spaces; a leaf (CA false, §6.2 rule 8)
/// names at least one.
fn common_name_problem(cn: &str, leaf: bool) -> Option<String> {
    let Some((roles, _)) = cn.split_once('.') else {
        return Some("has no period ending the list of roles".into());
    };
    if roles.is_empty() {
        return leaf.then(|| "names no role, which a leaf certificate (CA false) shall".into());
    }
    let ok = roles
        .split(' ')
        .all(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphabetic()));
    (!ok).then(|| {
        format!("has roles '{roles}' that are not words of letters separated by single spaces")
    })
}

/// Whether the AuthorityKeyIdentifier of `cert` fails to identify
/// `issuer`: by keyIdentifier, or by authorityCertSerialNumber (and
/// authorityCertIssuer, when it is a directory name).
fn aki_problem(cert: &Cert, issuer: &Cert) -> Option<String> {
    let Ok(Some((_, aki))) = cert
        .cert
        .tbs_certificate()
        .get_extension::<AuthorityKeyIdentifier>()
    else {
        // Missing: reported as a required extension.
        return None;
    };
    if aki.key_identifier.is_some() {
        return match cert.authority_key_names(issuer) {
            Some(false) => Some(format!(
                "its AuthorityKeyIdentifier keyIdentifier does not identify the key of its \
                 issuer's certificate '{}'",
                issuer.subject_text()
            )),
            _ => None,
        };
    }
    let Some(serial) = &aki.authority_cert_serial_number else {
        return Some(
            "its AuthorityKeyIdentifier has neither a keyIdentifier nor an \
             authorityCertSerialNumber, so it identifies no certificate"
                .into(),
        );
    };
    let serial_ok = serial.as_bytes() == issuer.serial_bytes();
    let issuer_ok = aki.authority_cert_issuer.iter().flatten().all(|g| match g {
        GeneralName::DirectoryName(n) => x509::names_equal(n, issuer.issuer()),
        _ => true,
    });
    (!(serial_ok && issuer_ok)).then(|| {
        format!(
            "its AuthorityKeyIdentifier names another certificate than its issuer's \
             certificate '{}' (serial number {})",
            issuer.subject_text(),
            issuer.serial()
        )
    })
}

/// The ST 2067-2 edition a profile finding of a Packing List or SCM was
/// made for, as context: those are read before the package's edition is
/// known, so one is made per edition and the package keeps its own.
pub(crate) const FOR_EDITION: &str = "core_constraints_edition";

/// The ST 2067-2 clause that requires ST 430-2 of what `scope` covers in
/// ST 2067-2 edition `imf`, and the ST 430-2 edition it references.
fn referenced(
    scope: Scope,
    imf: crate::catalogue::st2067_2::St2067_2Edition,
) -> (&'static str, St430_2Edition) {
    use crate::catalogue::st2067_2::St2067_2Edition::{V2013, V2016, V2020};
    let clause = match (scope, imf) {
        (Scope::SigningCertificate, _) => "6.10",
        (Scope::Chain, V2013) => "7.3",
        (Scope::Chain, V2016 | V2020) => "7.3.2",
    };
    let ed = match imf {
        V2013 | V2016 => St430_2Edition::V2006,
        V2020 => St430_2Edition::V2017,
    };
    (clause, ed)
}

use crate::catalogue::st430_2::{self, St430_2Edition};

/// The profile findings of `o` as issues, for the certificates `scope`
/// selects under ST 2067-2 edition `imf`; `of` names the kind of document
/// ("CPL"). `Err` with the reason when nothing was checked.
pub(crate) fn issues(
    o: &Outcome,
    scope: Scope,
    imf: crate::catalogue::st2067_2::St2067_2Edition,
    of: &str,
) -> Result<Vec<crate::diagnostics::ValidationIssue>, String> {
    use crate::diagnostics::rule::Edition as _;
    let (clause, ed) = referenced(scope, imf);
    let findings = check(
        o,
        scope,
        match ed {
            St430_2Edition::V2006 => Edition::V2006,
            St430_2Edition::V2017 => Edition::V2017,
        },
    )?;
    Ok(findings
        .into_iter()
        .map(|f| {
            let (rule, what) = rule_of(f.kind);
            crate::diagnostics::ValidationIssue::from_rule(
                rule,
                ed,
                format!("A {of} signing certificate breaks ST 430-2: {what}."),
            )
            .with_detail(f.detail)
            .with_path(cert_path(f.x509_data))
            .with_context(
                "certificate_profile_of",
                format!("ST 2067-2:{} §{clause}", imf.label()),
            )
            .with_context(FOR_EDITION, imf.label())
        })
        .collect())
}

fn rule_of(
    kind: Kind,
) -> (
    &'static crate::diagnostics::rule::Rule<St430_2Edition>,
    &'static str,
) {
    match kind {
        Kind::NotVersion3 => (
            &st430_2::CertificateNotVersion3,
            "it is not an X.509 version 3 certificate",
        ),
        Kind::SignatureAlgorithm => (
            &st430_2::CertificateSignatureAlgorithm,
            "it is not signed with sha256WithRSAEncryption",
        ),
        Kind::PublicKey => (
            &st430_2::CertificatePublicKey,
            "its key is not a 2048-bit RSA key with exponent 65537",
        ),
        Kind::SerialNumber => (
            &st430_2::CertificateSerialNumber,
            "its serial number is not an unsigned number of at most 64 bits",
        ),
        Kind::ValidityEncoding => (
            &st430_2::CertificateValidityEncoding,
            "its validity dates are not encoded as required",
        ),
        Kind::RequiredExtensionMissing => (
            &st430_2::CertificateRequiredExtensionMissing,
            "it lacks a required extension",
        ),
        Kind::UnknownCriticalExtension => (
            &st430_2::CertificateUnknownCriticalExtension,
            "it has a critical extension ST 430-2 does not define",
        ),
        Kind::BasicConstraints => (
            &st430_2::CertificateBasicConstraints,
            "its BasicConstraints do not fit its CA bit or its place in the chain",
        ),
        Kind::KeyUsage => (
            &st430_2::CertificateKeyUsage,
            "its KeyUsage does not fit its role",
        ),
        Kind::CaCrlSign => (
            &st430_2::CertificateCaCrlSign,
            "it is a CA certificate with cRLSign, which Table 2 does not allow",
        ),
        Kind::SigningCertificateIsCa => (
            &st430_2::CertificateSigningCertificateIsCa,
            "it is a CA certificate, not a leaf certificate",
        ),
        Kind::NameAttributes => (
            &st430_2::CertificateNameAttributes,
            "its names do not hold the attributes required",
        ),
        Kind::OrganizationNameMismatch => (
            &st430_2::CertificateOrganizationNameMismatch,
            "its OrganizationName differs from its issuer's",
        ),
        Kind::CommonNameRoles => (
            &st430_2::CertificateCommonNameRoles,
            "its CommonName does not name its roles as required",
        ),
        Kind::DnQualifier => (
            &st430_2::CertificateDnQualifier,
            "a dnQualifier is not the thumbprint of the key it names",
        ),
        Kind::AuthorityKeyIdentifier => (
            &st430_2::CertificateAuthorityKeyIdentifier,
            "its AuthorityKeyIdentifier does not identify its issuer's certificate",
        ),
        Kind::ValidityNotNested => (
            &st430_2::CertificateValidityNotNested,
            "it is valid outside the validity period of its issuer's certificate",
        ),
    }
}

/// The `X509Certificate` of `KeyInfo` `X509Data` number `n` (from 1), as
/// a path below the root element: where a profile finding points. The
/// signature code prefixes the root's name.
pub(crate) fn cert_path(n: usize) -> String {
    format!("Signature/KeyInfo/X509Data[{n}]/X509Certificate")
}

/// The certificates of the `KeyInfo` of one signed document of a package,
/// for the uniqueness check of [`uniqueness_issues`].
pub(crate) struct SignedCerts {
    /// The file of the document.
    file: String,
    /// A Sidecar Composition Map, whose signing certificate ST 430-2
    /// applies to from ST 2067-2:2020 only.
    scm: bool,
    /// The local name of its root element.
    root: String,
    /// Each certificate that could be read, with the number of its
    /// `X509Data` and its DER.
    certs: Vec<(usize, Cert, Vec<u8>)>,
}

/// The certificates of the Signature's `KeyInfo` of the document `xml`
/// at `file`; `None` when it has none.
pub(crate) fn signed_certs(file: &str, xml: &str, scm: bool) -> Option<SignedCerts> {
    use x509_cert::der::Encode;
    let form = if scm {
        super::read_with(xml, Some(crate::scm::SCM_NAMESPACE))
    } else {
        super::read(xml)
    };
    if !form.signature {
        return None;
    }
    let certs: Vec<_> = form
        .key_info_x509
        .iter()
        .enumerate()
        .filter_map(|(i, x)| {
            let c = Cert::from_base64(x.certificate.as_deref()?).ok()?;
            let der = c.cert.to_der().ok()?;
            Some((i + 1, c, der))
        })
        .collect();
    // The root element's local name (the document was read above, so it
    // has one).
    let mut reader = quick_xml::Reader::from_str(xml);
    let root = loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(s)) => break s.local_name().as_ref().to_string(),
            Ok(quick_xml::events::Event::Eof) | Err(_) => break String::new(),
            _ => {}
        }
    };
    (!certs.is_empty()).then(|| SignedCerts {
        file: file.to_string(),
        scm,
        root,
        certs,
    })
}

/// Different certificates of the package's signatures that share what
/// ST 430-2 Table 2 makes unique: the serial number per issuer, and the
/// subject name (with the key it names). One issue per pair, made for
/// each ST 2067-2 edition (see [`FOR_EDITION`]); certificates of an SCM
/// count from ST 2067-2:2020 only.
pub(crate) fn uniqueness_issues(docs: &[SignedCerts]) -> Vec<crate::diagnostics::ValidationIssue> {
    use crate::catalogue::st2067_2::St2067_2Edition;
    use crate::diagnostics::rule::Edition as _;
    let mut out = Vec::new();
    for imf in [
        St2067_2Edition::V2013,
        St2067_2Edition::V2016,
        St2067_2Edition::V2020,
    ] {
        let (_, ed) = referenced(Scope::Chain, imf);
        let mut all: Vec<(&SignedCerts, usize, &Cert, &[u8])> = Vec::new();
        for d in docs
            .iter()
            .filter(|d| !d.scm || imf == St2067_2Edition::V2020)
        {
            for (n, c, der) in &d.certs {
                // The same certificate in several places is one.
                if !all.iter().any(|(_, _, _, x)| *x == der.as_slice()) {
                    all.push((d, *n, c, der));
                }
            }
        }
        let at = |(d, n, c, _): &(&SignedCerts, usize, &Cert, &[u8])| {
            format!(
                "certificate '{}' (X509Data {n} of {})",
                c.subject_text(),
                crate::diagnostics::short_name(&d.file)
            )
        };
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                let (ca, cb) = (a.2, b.2);
                let mut found = Vec::new();
                if ca.serial_bytes() == cb.serial_bytes()
                    && x509::names_equal(ca.issuer(), cb.issuer())
                {
                    found.push((
                        "Two different certificates have the same issuer and serial number",
                        format!(
                            "{} and {} are both serial number {} of issuer '{}'",
                            at(a),
                            at(b),
                            ca.serial(),
                            ca.issuer()
                        ),
                    ));
                }
                if x509::names_equal(ca.subject(), cb.subject())
                    && ca.key_thumbprint() != cb.key_thumbprint()
                {
                    found.push((
                        "Two certificates have the same subject name but different keys",
                        format!(
                            "{} and {} have the same subject name, with key thumbprints {} and {}",
                            at(a),
                            at(b),
                            ca.key_thumbprint(),
                            cb.key_thumbprint()
                        ),
                    ));
                }
                for (message, detail) in found {
                    out.push(
                        crate::diagnostics::ValidationIssue::from_rule(
                            &st430_2::CertificateNotUnique,
                            ed,
                            format!("{message} in the signatures of the package."),
                        )
                        .with_detail(detail)
                        .with_file(&b.0.file)
                        .with_path(format!("{}/{}", b.0.root, cert_path(b.1)))
                        .with_context(FOR_EDITION, imf.label()),
                    );
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::test_signing::*;
    use super::*;

    fn kinds(pem: &str, issuer: Option<&str>, pos: usize, ed: Edition) -> Vec<Kind> {
        let c = cert(pem);
        let i = issuer.map(cert);
        let mut k: Vec<Kind> = cert_findings(&c, i.as_ref(), pos, ed)
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        k.dedup();
        k
    }

    #[test]
    fn the_test_chain_conforms() {
        for ed in [Edition::V2006, Edition::V2017] {
            assert_eq!(kinds(SIGNER_CERT, Some(ROOT_CERT), 0, ed), []);
            assert_eq!(kinds(ROOT_CERT, Some(ROOT_CERT), 1, ed), []);
        }
    }

    /// Covers: `ST430-2/CertificateSignatureAlgorithm`,
    /// `ST430-2/CertificatePublicKey`, `ST430-2/CertificateSerialNumber`,
    /// `ST430-2/CertificateValidityNotNested`
    #[test]
    fn key_serial_algorithm_and_validity() {
        assert_eq!(
            kinds(BAD_KEY_CERT, Some(ROOT_CERT), 0, Edition::V2017),
            [
                Kind::SignatureAlgorithm,
                Kind::PublicKey,
                Kind::SerialNumber,
                Kind::ValidityNotNested
            ]
        );
    }

    /// Covers: `ST430-2/CertificateRequiredExtensionMissing`,
    /// `ST430-2/CertificateUnknownCriticalExtension`, `ST430-2/CertificateKeyUsage`,
    /// `ST430-2/CertificateNameAttributes`, `ST430-2/CertificateOrganizationNameMismatch`,
    /// `ST430-2/CertificateCommonNameRoles`, `ST430-2/CertificateDnQualifier`
    #[test]
    fn names_extensions_and_key_usage() {
        let k = kinds(BAD_NAMES_CERT, Some(ROOT_CERT), 0, Edition::V2017);
        for want in [
            Kind::RequiredExtensionMissing,
            Kind::UnknownCriticalExtension,
            Kind::KeyUsage,
            Kind::NameAttributes,
            Kind::OrganizationNameMismatch,
            Kind::CommonNameRoles,
            Kind::DnQualifier,
        ] {
            assert!(k.contains(&want), "{want:?} not in {k:?}");
        }
        assert!(!k.contains(&Kind::SignatureAlgorithm), "{k:?}");
    }

    /// Covers: `ST430-2/CertificateBasicConstraints`, `ST430-2/CertificateKeyUsage`,
    /// `ST430-2/CertificateSigningCertificateIsCa`, `ST430-2/CertificateDnQualifier`,
    /// `ST430-2/CertificateAuthorityKeyIdentifier`
    #[test]
    fn certificate_signing_certificates() {
        // A CA without PathLenConstraint and with digitalSignature, by
        // its CA bit wherever it is in the chain.
        for pos in [0, 1] {
            let k = kinds(BAD_CA_CERT, Some(ROOT_CERT), pos, Edition::V2017);
            assert!(
                k.starts_with(&[Kind::BasicConstraints]) && k.contains(&Kind::KeyUsage),
                "{k:?}"
            );
            assert!(!k.contains(&Kind::CommonNameRoles), "{k:?}");
        }
        // The root's PathLenConstraint of 1 allows one CA below it.
        assert_eq!(kinds(ROOT_CERT, Some(ROOT_CERT), 2, Edition::V2017), []);
        assert_eq!(
            kinds(ROOT_CERT, Some(ROOT_CERT), 3, Edition::V2017),
            [Kind::BasicConstraints]
        );
        // The root used as the signer's certificate: a correct CA
        // certificate, so only that the signer is not a leaf.
        assert_eq!(
            kinds(ROOT_CERT, Some(ROOT_CERT), 0, Edition::V2017),
            [Kind::SigningCertificateIsCa]
        );
        // A leaf certificate (CA false) that issues another one of the
        // chain gets the leaf rules and is reported for its CA bit.
        assert_eq!(
            kinds(SIGNER_CERT, Some(ROOT_CERT), 1, Edition::V2017),
            [Kind::BasicConstraints]
        );
        // A signer's certificate below another issuer: dnQualifier, the
        // AuthorityKeyIdentifier and the validity do not fit.
        assert_eq!(
            kinds(SIGNER_CERT, Some(BAD_CA_CERT), 0, Edition::V2017),
            [Kind::DnQualifier, Kind::AuthorityKeyIdentifier]
        );
    }

    #[test]
    fn certificates_unique_in_the_package() {
        use x509_cert::der::Encode;
        let doc = |file: &str, scm: bool, pems: &[&str]| SignedCerts {
            file: file.into(),
            scm,
            root: "CompositionPlaylist".into(),
            certs: pems
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let c = cert(p);
                    let der = c.cert.to_der().unwrap();
                    (i + 1, c, der)
                })
                .collect(),
        };
        let codes = |docs: &[SignedCerts]| -> Vec<String> {
            uniqueness_issues(docs)
                .into_iter()
                .map(|i| format!("{} {}", i.context[FOR_EDITION], i.code))
                .collect()
        };
        // The same chain in two documents: nothing.
        let chain = [SIGNER_CERT, ROOT_CERT];
        assert!(codes(&[doc("PKL.xml", false, &chain), doc("CPL.xml", false, &chain)]).is_empty());
        // A copy of the bad CA certificate with another signature value:
        // a different certificate with the same issuer and serial number,
        // reported once, for each ST 2067-2 edition.
        let mut der = cert(BAD_CA_CERT).cert.to_der().unwrap();
        *der.last_mut().unwrap() ^= 1;
        let twin = {
            use base64::Engine;
            let c =
                Cert::from_base64(&base64::engine::general_purpose::STANDARD.encode(&der)).unwrap();
            (1, c, der)
        };
        let mut cpl = doc("CPL.xml", false, &[]);
        cpl.certs.push(twin);
        let found = codes(&[doc("PKL.xml", false, &[BAD_CA_CERT, ROOT_CERT]), cpl]);
        assert_eq!(
            found,
            [
                "2013 ST430-2:2006:5.2/CertificateNotUnique",
                "2016 ST430-2:2006:5.2/CertificateNotUnique",
                "2020 ST430-2:2017:5.2/CertificateNotUnique"
            ]
        );
        // Two roots with the same subject name and different keys; an SCM
        // counts from ST 2067-2:2020 only.
        let found = codes(&[
            doc("PKL.xml", false, &[ROOT_CERT]),
            doc("SCM.xml", true, &[SAME_NAME_ROOT_CERT]),
        ]);
        assert_eq!(found, ["2020 ST430-2:2017:5.2/CertificateNotUnique"]);
        let issue = &uniqueness_issues(&[
            doc("PKL.xml", false, &[ROOT_CERT]),
            doc("CPL.xml", false, &[SAME_NAME_ROOT_CERT]),
        ])[0];
        assert!(
            issue.message.contains("same subject name"),
            "{}",
            issue.message
        );
    }

    #[test]
    fn common_name_roles() {
        let roles = |cn: &str, leaf: bool| common_name_problem(cn, leaf).is_none();
        assert!(roles("CS SM.device", true) && roles(".ca", false));
        assert!(!roles(".device", true) && !roles("CS  SM.x", true) && !roles("C1.x", true));
        assert!(!roles("no period", false));
    }
}
