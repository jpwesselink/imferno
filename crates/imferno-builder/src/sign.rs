//! Signed documents: an XML Signature (W3C XML-DSig, enveloped, inclusive
//! C14N 1.0) on a CPL, Packing List or Sidecar Composition Map, as
//! ST 2067-2 §6.9, ST 429-8 §5.9/§5.10 and ST 2067-9 §7.2.4/§7.2.5 ask, made
//! with an X.509 chain of a root CA and a signer certificate in the
//! ST 430-2 profile.
//!
//! TEST VALUES ONLY. Every key is generated from the package seed and a
//! label (SHA-256 in counter mode as the random source), so it is the same
//! on every run and anyone can derive it: these keys and certificates
//! protect nothing and must never sign anything real. Their names say so
//! (`test-only`).
//!
//! The certificates are written here as DER, so a recipe can break one
//! ST 430-2 requirement at a time ([`CertEdit`]); the issuer signs the
//! changed certificate, so the chain still verifies. The canonical form
//! that is digested and signed is written by [`canonical`], a small C14N
//! for the documents the builder writes, independent of the validator's.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use base64::Engine;
use rsa::traits::PublicKeyParts;
use rsa::{BoxedUint, Pkcs1v15Sign, PrivateKey};
use sha1::Sha1;
use sha2::{Digest, Sha256};

use crate::xml_edit::Doc;

pub const DSIG_NS: &str = "http://www.w3.org/2000/09/xmldsig#";
pub const C14N: &str = "http://www.w3.org/TR/2001/REC-xml-c14n-20010315";
pub const C14N_WITH_COMMENTS: &str = "http://www.w3.org/TR/2001/REC-xml-c14n-20010315#WithComments";
pub const ENVELOPED: &str = "http://www.w3.org/2000/09/xmldsig#enveloped-signature";
pub const SHA1_URI: &str = "http://www.w3.org/2000/09/xmldsig#sha1";
pub const SHA256_URI: &str = "http://www.w3.org/2001/04/xmlenc#sha256";
pub const RSA_SHA256: &str = "http://www.w3.org/2001/04/xmldsig-more#rsa-sha256";
pub const RSA_SHA1: &str = "http://www.w3.org/2000/09/xmldsig#rsa-sha1";

const DIGEST_PLACEHOLDER: &str = "DIGEST-TO-BE-FILLED";
const SIGNATURE_PLACEHOLDER: &str = "SIGNATURE-TO-BE-FILLED";

// ─── Deterministic keys ─────────────────────────────────────────────────────

/// SHA-256 of a key label and a counter: the random source of the TEST
/// keys. Deterministic on purpose; never use it for a real key.
struct SeedRng {
    label: Vec<u8>,
    counter: u64,
    buf: Vec<u8>,
}

impl SeedRng {
    fn new(seed: u64, label: &str) -> Self {
        let mut l = seed.to_be_bytes().to_vec();
        l.extend_from_slice(b"test-only-key/");
        l.extend_from_slice(label.as_bytes());
        SeedRng {
            label: l,
            counter: 0,
            buf: Vec::new(),
        }
    }

    fn fill(&mut self, dst: &mut [u8]) {
        while self.buf.len() < dst.len() {
            let mut h = Sha256::new();
            h.update(&self.label);
            h.update(self.counter.to_be_bytes());
            self.counter += 1;
            self.buf.extend_from_slice(&h.finalize());
        }
        dst.copy_from_slice(&self.buf[..dst.len()]);
        self.buf.drain(..dst.len());
    }
}

impl rsa::rand_core::TryRng for SeedRng {
    type Error = core::convert::Infallible;
    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        let mut b = [0u8; 4];
        self.fill(&mut b);
        Ok(u32::from_le_bytes(b))
    }
    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        let mut b = [0u8; 8];
        self.fill(&mut b);
        Ok(u64::from_le_bytes(b))
    }
    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Self::Error> {
        self.fill(dst);
        Ok(())
    }
}

impl rsa::rand_core::TryCryptoRng for SeedRng {}

/// The size and public exponent of a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeySpec {
    pub bits: usize,
    pub exponent: u64,
}

impl KeySpec {
    /// ST 430-2 §5.2: 2048 bits, exponent 65537.
    pub const PROFILE: KeySpec = KeySpec {
        bits: 2048,
        exponent: 65537,
    };
}

type KeyCell = Arc<OnceLock<Arc<PrivateKey>>>;
/// Per seed, label and size: the key, generated once.
type KeyCache = Mutex<HashMap<(u64, String, KeySpec), KeyCell>>;

/// The TEST key of `seed` and `label`, generated once per process.
pub fn test_key(seed: u64, label: &str, spec: KeySpec) -> Arc<PrivateKey> {
    static CACHE: OnceLock<KeyCache> = OnceLock::new();
    let cell = CACHE
        .get_or_init(Default::default)
        .lock()
        .expect("key cache")
        .entry((seed, label.to_string(), spec))
        .or_default()
        .clone();
    cell.get_or_init(|| {
        let mut rng = SeedRng::new(seed, &format!("{label}/{}/{}", spec.bits, spec.exponent));
        Arc::new(
            PrivateKey::new_with_exp(&mut rng, spec.bits, BoxedUint::from(spec.exponent))
                .expect("a test RSA key"),
        )
    })
    .clone()
}

// ─── DER ────────────────────────────────────────────────────────────────────

mod der {
    pub fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
        let mut v = vec![tag];
        let n = content.len();
        if n < 0x80 {
            v.push(n as u8);
        } else {
            let b = n.to_be_bytes();
            let skip = b.iter().take_while(|x| **x == 0).count();
            v.push(0x80 | (b.len() - skip) as u8);
            v.extend_from_slice(&b[skip..]);
        }
        v.extend_from_slice(content);
        v
    }
    pub fn seq(parts: &[Vec<u8>]) -> Vec<u8> {
        tlv(0x30, &parts.concat())
    }
    pub fn set(parts: &[Vec<u8>]) -> Vec<u8> {
        tlv(0x31, &parts.concat())
    }
    /// An INTEGER of the unsigned big-endian magnitude `b`.
    pub fn uint(b: &[u8]) -> Vec<u8> {
        let skip = b
            .iter()
            .take_while(|x| **x == 0)
            .count()
            .min(b.len().saturating_sub(1));
        let mut c = b[skip..].to_vec();
        if c.is_empty() {
            c.push(0);
        }
        if c[0] & 0x80 != 0 {
            c.insert(0, 0);
        }
        tlv(0x02, &c)
    }
    pub fn small(n: u64) -> Vec<u8> {
        uint(&n.to_be_bytes())
    }
    pub fn oid(dotted: &str) -> Vec<u8> {
        let arcs: Vec<u128> = dotted
            .split('.')
            .map(|a| a.parse().expect("OID arc"))
            .collect();
        let mut c = Vec::new();
        let mut push = |mut v: u128| {
            let mut tmp = vec![(v & 0x7f) as u8];
            v >>= 7;
            while v > 0 {
                tmp.push(0x80 | (v & 0x7f) as u8);
                v >>= 7;
            }
            tmp.reverse();
            c.extend(tmp);
        };
        push(arcs[0] * 40 + arcs[1]);
        for a in &arcs[2..] {
            push(*a);
        }
        tlv(0x06, &c)
    }
    pub fn boolean(b: bool) -> Vec<u8> {
        tlv(0x01, &[if b { 0xff } else { 0 }])
    }
    pub fn null() -> Vec<u8> {
        vec![0x05, 0]
    }
    pub fn octets(b: &[u8]) -> Vec<u8> {
        tlv(0x04, b)
    }
    pub fn bits(b: &[u8], unused: u8) -> Vec<u8> {
        let mut c = vec![unused];
        c.extend_from_slice(b);
        tlv(0x03, &c)
    }
    /// `[n]` EXPLICIT.
    pub fn explicit(n: u8, content: &[u8]) -> Vec<u8> {
        tlv(0xa0 | n, content)
    }
}

// ─── Certificates ───────────────────────────────────────────────────────────

const RSA_ENCRYPTION: &str = "1.2.840.113549.1.1.1";
const SHA256_WITH_RSA: &str = "1.2.840.113549.1.1.11";
const SHA1_WITH_RSA: &str = "1.2.840.113549.1.1.5";
/// An extension the profile does not define (the one the validator's own
/// test certificates use), marked critical by the `extension =
/// unknown-critical` edit. X.509 readers take OID arcs of at most 32 bits.
const UNKNOWN_EXTENSION: &str = "1.3.6.1.4.1.99999.1";

/// The name attributes a certificate edit can name.
const ATTRS: &[(&str, &str)] = &[
    ("C", "2.5.4.6"),
    ("O", "2.5.4.10"),
    ("OU", "2.5.4.11"),
    ("CN", "2.5.4.3"),
    ("dnQualifier", "2.5.4.46"),
];

/// A name attribute's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttrValue {
    Printable(String),
    Utf8(String),
    /// The ST 430-2 §5.4 thumbprint of the certificate's own key (a
    /// subject dnQualifier).
    Thumbprint,
}

/// What the AuthorityKeyIdentifier names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aki {
    Issuer,
    /// The key identifier of a key that is not the issuer's.
    Other,
    Absent,
}

/// One certificate of the chain, as the profile wants it unless edited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertSpec {
    /// The version INTEGER (2: X.509 v3).
    pub version: u8,
    /// Signed with sha1WithRSAEncryption instead of sha256WithRSAEncryption.
    pub sha1: bool,
    pub key: KeySpec,
    /// The label its key is derived from.
    pub key_label: String,
    /// The serial number's INTEGER content, as written.
    pub serial: Vec<u8>,
    pub not_before: (u16, u8, u8),
    pub not_after: (u16, u8, u8),
    /// notAfter as GeneralizedTime although it is before 2050.
    pub not_after_generalized: bool,
    /// `(CA, PathLenConstraint)`; `None`: no BasicConstraints.
    pub basic_constraints: Option<(bool, Option<u8>)>,
    /// The KeyUsage bits (bit 0 digitalSignature … bit 6 cRLSign).
    pub key_usage: Option<u8>,
    pub aki: Aki,
    pub unknown_critical: bool,
    /// The subject, most significant attribute first; one per RDN.
    pub subject: Vec<(String, AttrValue)>,
}

/// KeyUsage bit numbers (RFC 5280 §4.2.1.3).
const KEY_USAGES: &[(&str, u8)] = &[
    ("digitalSignature", 0),
    ("nonRepudiation", 1),
    ("keyEncipherment", 2),
    ("dataEncipherment", 3),
    ("keyAgreement", 4),
    ("keyCertSign", 5),
    ("cRLSign", 6),
];

fn usage(names: &[&str]) -> u8 {
    names
        .iter()
        .map(|n| {
            let b = KEY_USAGES
                .iter()
                .find(|(k, _)| k == n)
                .expect("a key usage")
                .1;
            1u8 << b
        })
        .fold(0, |a, b| a | b)
}

/// Which certificate of the chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Root,
    Signer,
}

/// A change to one certificate of a document's chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertEdit {
    pub which: Which,
    pub change: CertChange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CertChange {
    Version(u8),
    Sha1,
    Key(KeySpec),
    /// Another key of the profile's size (another label).
    OtherKey,
    Serial(Vec<u8>),
    NotAfter(u16, u8, u8),
    NotAfterGeneralized,
    BasicConstraints(Option<(bool, Option<u8>)>),
    KeyUsage(Option<u8>),
    Aki(Aki),
    UnknownCritical,
    /// A subject attribute set (`Some`) or removed (`None`).
    Subject(String, Option<AttrValue>),
}

impl CertEdit {
    /// Parse `<root|signer>/<field>` = `value` (see
    /// [`crate::recipe::MutationSpec`]).
    pub fn parse(path: &str, value: &str) -> Result<CertEdit, String> {
        let (which, field) = path.split_once('/').ok_or("cert/<root|signer>/<field>")?;
        let which = match which {
            "root" => Which::Root,
            "signer" => Which::Signer,
            _ => return Err("the certificate is root or signer".into()),
        };
        let num = |p: &str| -> Result<u64, String> {
            value
                .strip_prefix(p)
                .and_then(|n| n.parse().ok())
                .ok_or(format!("{p}<n>"))
        };
        let change = match field {
            "version" => CertChange::Version(u8::try_from(num("u8:")?).map_err(|_| "u8")?),
            "signature_algorithm" if value == "sha1" => CertChange::Sha1,
            "key" if value == "other" => CertChange::OtherKey,
            "key" => {
                let mut k = KeySpec::PROFILE;
                if value.starts_with("bits:") {
                    k.bits = num("bits:")? as usize;
                    if !(1024..=4096).contains(&k.bits) {
                        return Err("1024 to 4096 bits".into());
                    }
                } else {
                    k.exponent = num("exp:")?;
                    if k.exponent < 3 || k.exponent.is_multiple_of(2) {
                        return Err("an odd exponent of 3 or more".into());
                    }
                }
                CertChange::Key(k)
            }
            "serial" => CertChange::Serial(
                value
                    .strip_prefix("hex:")
                    .and_then(crate::recipe::hex)
                    .filter(|b| !b.is_empty() && b.len() <= 20)
                    .ok_or("hex:<1 to 20 bytes>")?,
            ),
            "not_after" => {
                let d = value.strip_prefix("date:").ok_or("date:YYYY-MM-DD")?;
                let p: Vec<u16> = d
                    .split('-')
                    .map(|x| x.parse().map_err(|_| "date:YYYY-MM-DD"))
                    .collect::<Result<_, _>>()?;
                match p.as_slice() {
                    [y, m, d]
                        if (1950..=9999).contains(y)
                            && (1..=12).contains(m)
                            && (1..=28).contains(d) =>
                    {
                        CertChange::NotAfter(*y, *m as u8, *d as u8)
                    }
                    _ => return Err("date:YYYY-MM-DD (day 1 to 28)".into()),
                }
            }
            "not_after_encoding" if value == "generalized" => CertChange::NotAfterGeneralized,
            "basic_constraints" => CertChange::BasicConstraints(match value {
                "remove" => None,
                "leaf" => Some((false, None)),
                "ca-no-pathlen" => Some((true, None)),
                v => {
                    let (ca, n) = v
                        .split_once("-pathlen:")
                        .ok_or("remove, leaf, ca-no-pathlen, leaf-pathlen:<n> or ca-pathlen:<n>")?;
                    let n: u8 = n.parse().map_err(|_| "pathlen:<u8>")?;
                    match ca {
                        "ca" => Some((true, Some(n))),
                        "leaf" => Some((false, Some(n))),
                        _ => return Err("leaf-pathlen:<n> or ca-pathlen:<n>".into()),
                    }
                }
            }),
            "key_usage" if value == "remove" => CertChange::KeyUsage(None),
            "key_usage" => {
                let names: Vec<&str> = value.split(',').map(str::trim).collect();
                if let Some(n) = names
                    .iter()
                    .find(|n| !KEY_USAGES.iter().any(|(k, _)| k == *n))
                {
                    return Err(format!("{n} is not a key usage"));
                }
                CertChange::KeyUsage(Some(usage(&names)))
            }
            "authority_key_id" => CertChange::Aki(match value {
                "remove" => Aki::Absent,
                "other" => Aki::Other,
                _ => return Err("remove or other".into()),
            }),
            "extension" if value == "unknown-critical" => CertChange::UnknownCritical,
            f if f.starts_with("subject/") => {
                let attr = &f["subject/".len()..];
                if !ATTRS.iter().any(|(a, _)| *a == attr) {
                    return Err(format!("{attr}: one of C, O, OU, CN, dnQualifier"));
                }
                let v = if value == "remove" {
                    None
                } else if let Some(t) = value.strip_prefix("text:") {
                    if !t
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || " '()+,-./:=?".contains(c))
                    {
                        return Err("text: takes PrintableString characters".into());
                    }
                    Some(AttrValue::Printable(t.to_string()))
                } else if let Some(t) = value.strip_prefix("utf8:") {
                    Some(AttrValue::Utf8(t.to_string()))
                } else {
                    return Err("remove, text:<v> or utf8:<v>".into());
                };
                CertChange::Subject(attr.to_string(), v)
            }
            _ => return Err(format!("unknown certificate field {field:?}")),
        };
        Ok(CertEdit { which, change })
    }
}

impl CertSpec {
    /// The root CA: self-signed, CA with PathLenConstraint 0 (no
    /// certificate signing certificate below it), keyCertSign.
    pub fn root(seed: u64) -> CertSpec {
        CertSpec {
            version: 2,
            sha1: false,
            key: KeySpec::PROFILE,
            key_label: "root".into(),
            serial: serial(seed, "root"),
            not_before: (2025, 1, 1),
            not_after: (2049, 12, 31),
            not_after_generalized: false,
            basic_constraints: Some((true, Some(0))),
            key_usage: Some(usage(&["keyCertSign"])),
            aki: Aki::Issuer,
            unknown_critical: false,
            subject: name(".test-only-root"),
        }
    }

    /// The signer: a leaf issued by the root, digitalSignature and
    /// keyEncipherment (both, as ST 430-2:2006 asks), role CS.
    pub fn signer(seed: u64) -> CertSpec {
        CertSpec {
            key_label: "signer".into(),
            serial: serial(seed, "signer"),
            not_before: (2025, 1, 2),
            not_after: (2049, 12, 30),
            basic_constraints: Some((false, None)),
            key_usage: Some(usage(&["digitalSignature", "keyEncipherment"])),
            subject: name("CS.test-only-signer"),
            ..CertSpec::root(seed)
        }
    }

    fn apply(&mut self, c: &CertChange) {
        match c {
            CertChange::Version(v) => self.version = *v,
            CertChange::Sha1 => self.sha1 = true,
            CertChange::Key(k) => self.key = *k,
            CertChange::OtherKey => self.key_label.push_str("/other"),
            CertChange::Serial(s) => self.serial = s.clone(),
            CertChange::NotAfter(y, m, d) => self.not_after = (*y, *m, *d),
            CertChange::NotAfterGeneralized => self.not_after_generalized = true,
            CertChange::BasicConstraints(b) => self.basic_constraints = *b,
            CertChange::KeyUsage(k) => self.key_usage = *k,
            CertChange::Aki(a) => self.aki = *a,
            CertChange::UnknownCritical => self.unknown_critical = true,
            CertChange::Subject(attr, v) => {
                let at = self.subject.iter().position(|(a, _)| a == attr);
                match (at, v) {
                    (Some(i), Some(v)) => self.subject[i].1 = v.clone(),
                    (Some(i), None) => {
                        self.subject.remove(i);
                    }
                    // A new attribute: a CountryName goes first (most
                    // significant), any other last.
                    (None, Some(v)) if attr == "C" => {
                        self.subject.insert(0, (attr.clone(), v.clone()))
                    }
                    (None, Some(v)) => self.subject.push((attr.clone(), v.clone())),
                    (None, None) => {}
                }
            }
        }
    }
}

/// A positive serial number of at most 63 bits, from the seed.
fn serial(seed: u64, label: &str) -> Vec<u8> {
    let d = Sha256::digest(format!("{seed}/test-only-serial/{label}").as_bytes());
    let mut b = [0u8; 8];
    b.copy_from_slice(&d[..8]);
    b[0] &= 0x7f;
    b[0] |= 0x01;
    b.to_vec()
}

/// O, OU, CN and the key's thumbprint as dnQualifier, as PrintableStrings
/// (ST 430-2 §5.3).
fn name(cn: &str) -> Vec<(String, AttrValue)> {
    vec![
        ("O".into(), AttrValue::Printable("test-only.imferno".into())),
        (
            "OU".into(),
            AttrValue::Printable("test-only.imferno".into()),
        ),
        ("CN".into(), AttrValue::Printable(cn.into())),
        ("dnQualifier".into(), AttrValue::Thumbprint),
    ]
}

/// A written certificate.
#[derive(Debug, Clone)]
pub struct Cert {
    pub der: Vec<u8>,
    /// The DER of its subject Name.
    pub subject: Vec<u8>,
    /// Its subject in RFC 2253 form.
    pub subject_text: String,
    /// Its issuer in RFC 2253 form.
    pub issuer_text: String,
    /// Its serial number in decimal (as `X509SerialNumber` carries it).
    pub serial: String,
    /// The SHA-1 of its subjectPublicKey (thumbprint and key identifier).
    pub key_id: Vec<u8>,
    pub key: Arc<PrivateKey>,
}

fn rsa_public_der(key: &PrivateKey) -> Vec<u8> {
    der::seq(&[
        der::uint(&key.n().to_be_bytes()),
        der::uint(&key.e().to_be_bytes()),
    ])
}

fn name_der(attrs: &[(String, AttrValue)], thumbprint: &str) -> Vec<u8> {
    let rdns: Vec<Vec<u8>> = attrs
        .iter()
        .map(|(a, v)| {
            let oid = ATTRS.iter().find(|(n, _)| n == a).expect("an attribute").1;
            let value = match v {
                AttrValue::Printable(s) => der::tlv(0x13, s.as_bytes()),
                AttrValue::Utf8(s) => der::tlv(0x0c, s.as_bytes()),
                AttrValue::Thumbprint => der::tlv(0x13, thumbprint.as_bytes()),
            };
            der::set(&[der::seq(&[der::oid(oid), value])])
        })
        .collect();
    der::seq(&rdns)
}

/// RFC 2253: the last RDN first, specials escaped.
fn name_text(attrs: &[(String, AttrValue)], thumbprint: &str) -> String {
    attrs
        .iter()
        .rev()
        .map(|(a, v)| {
            let s = match v {
                AttrValue::Printable(s) | AttrValue::Utf8(s) => s.as_str(),
                AttrValue::Thumbprint => thumbprint,
            };
            let mut e = String::new();
            for (i, c) in s.chars().enumerate() {
                if ",+\"\\<>;".contains(c)
                    || (i == 0 && (c == '#' || c == ' '))
                    || (i + 1 == s.len() && c == ' ')
                {
                    e.push('\\');
                }
                e.push(c);
            }
            format!("{a}={e}")
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn time(y: u16, m: u8, d: u8, generalized: bool) -> Vec<u8> {
    if generalized || y >= 2050 {
        der::tlv(0x18, format!("{y:04}{m:02}{d:02}000000Z").as_bytes())
    } else {
        der::tlv(
            0x17,
            format!("{:02}{m:02}{d:02}000000Z", y % 100).as_bytes(),
        )
    }
}

fn decimal(b: &[u8]) -> String {
    // Unsigned magnitude, base 10 (serials are at most 20 bytes).
    let mut digits = vec![0u8];
    for byte in b {
        let mut carry = u32::from(*byte);
        for d in digits.iter_mut() {
            let v = u32::from(*d) * 256 + carry;
            *d = (v % 10) as u8;
            carry = v / 10;
        }
        while carry > 0 {
            digits.push((carry % 10) as u8);
            carry /= 10;
        }
    }
    let s: String = digits.iter().rev().map(|d| char::from(b'0' + d)).collect();
    let t = s.trim_start_matches('0');
    if t.is_empty() {
        "0".into()
    } else {
        t.to_string()
    }
}

fn rsa_sign(key: &PrivateKey, sha1: bool, data: &[u8]) -> Vec<u8> {
    if sha1 {
        key.sign(Pkcs1v15Sign::new::<Sha1>(), &Sha1::digest(data))
    } else {
        key.sign(Pkcs1v15Sign::new::<Sha256>(), &Sha256::digest(data))
    }
    .expect("RSA signature")
}

/// Write `spec`, issued by `issuer` (itself when `None`).
fn write_cert(seed: u64, spec: &CertSpec, issuer: Option<(&CertSpec, &Cert)>) -> Cert {
    let key = test_key(seed, &spec.key_label, spec.key);
    let public = rsa_public_der(&key);
    let key_id = Sha1::digest(&public).to_vec();
    let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    let thumb = b64(&key_id);
    let subject = name_der(&spec.subject, &thumb);
    let subject_text = name_text(&spec.subject, &thumb);
    let (issuer_name, issuer_text, issuer_key, issuer_key_id) = match issuer {
        Some((s, c)) => {
            let t = b64(&c.key_id);
            (
                name_der(&s.subject, &t),
                name_text(&s.subject, &t),
                c.key.clone(),
                c.key_id.clone(),
            )
        }
        None => (
            subject.clone(),
            subject_text.clone(),
            key.clone(),
            key_id.clone(),
        ),
    };
    let sig_oid = if spec.sha1 {
        SHA1_WITH_RSA
    } else {
        SHA256_WITH_RSA
    };
    let alg = der::seq(&[der::oid(sig_oid), der::null()]);
    let ext = |oid: &str, critical: bool, value: Vec<u8>| {
        let mut p = vec![der::oid(oid)];
        if critical {
            p.push(der::boolean(true));
        }
        p.push(der::octets(&value));
        der::seq(&p)
    };
    let mut exts = Vec::new();
    if let Some((ca, len)) = spec.basic_constraints {
        let mut p = Vec::new();
        if ca {
            p.push(der::boolean(true));
        }
        if let Some(n) = len {
            p.push(der::small(n.into()));
        }
        exts.push(ext("2.5.29.19", true, der::seq(&p)));
    }
    if let Some(bits) = spec.key_usage {
        let byte = bits.reverse_bits();
        let unused = byte.trailing_zeros().min(7) as u8;
        exts.push(ext("2.5.29.15", true, der::bits(&[byte], unused)));
    }
    exts.push(ext("2.5.29.14", false, der::octets(&key_id)));
    match spec.aki {
        Aki::Issuer => exts.push(ext(
            "2.5.29.35",
            false,
            der::seq(&[der::tlv(0x80, &issuer_key_id)]),
        )),
        Aki::Other => {
            let other = Sha1::digest(b"test-only: no such key").to_vec();
            exts.push(ext("2.5.29.35", false, der::seq(&[der::tlv(0x80, &other)])))
        }
        Aki::Absent => {}
    }
    if spec.unknown_critical {
        exts.push(ext(UNKNOWN_EXTENSION, true, der::null()));
    }
    let mut tbs = Vec::new();
    if spec.version != 0 {
        tbs.push(der::explicit(0, &der::small(spec.version.into())));
    }
    tbs.push(der::tlv(0x02, &spec.serial));
    tbs.push(alg.clone());
    tbs.push(issuer_name);
    tbs.push(der::seq(&[
        time(
            spec.not_before.0,
            spec.not_before.1,
            spec.not_before.2,
            false,
        ),
        time(
            spec.not_after.0,
            spec.not_after.1,
            spec.not_after.2,
            spec.not_after_generalized,
        ),
    ]));
    tbs.push(subject.clone());
    tbs.push(der::seq(&[
        der::seq(&[der::oid(RSA_ENCRYPTION), der::null()]),
        der::bits(&public, 0),
    ]));
    tbs.push(der::explicit(3, &der::seq(&exts)));
    let tbs = der::seq(&tbs);
    let sig = rsa_sign(&issuer_key, spec.sha1, &tbs);
    let der = der::seq(&[tbs, alg, der::bits(&sig, 0)]);
    let serial = if spec.serial.first().is_some_and(|b| b & 0x80 != 0) {
        format!("-{}", decimal(&spec.serial))
    } else {
        decimal(&spec.serial)
    };
    Cert {
        der,
        subject,
        subject_text,
        issuer_text,
        serial,
        key_id,
        key,
    }
}

/// The certificates a document is signed with: the signer's, then the
/// root's.
#[derive(Debug, Clone)]
pub struct Chain {
    pub signer: Cert,
    pub root: Cert,
}

impl Chain {
    /// The chain of `seed` with `edits` applied.
    pub fn build(seed: u64, edits: &[&CertEdit]) -> Chain {
        let mut root = CertSpec::root(seed);
        let mut signer = CertSpec::signer(seed);
        for e in edits {
            match e.which {
                Which::Root => root.apply(&e.change),
                Which::Signer => signer.apply(&e.change),
            }
        }
        let r = write_cert(seed, &root, None);
        let s = write_cert(seed, &signer, Some((&root, &r)));
        Chain { signer: s, root: r }
    }
}

// ─── The signature ──────────────────────────────────────────────────────────

/// The DigestMethod a document of kind `doc` is signed with: SHA-1 for a
/// Packing List (ST 429-8 §5.10), SHA-256 otherwise (ST 2067-2 §6.9).
pub fn digest_uri(doc: Doc) -> &'static str {
    match doc {
        Doc::Pkl | Doc::SupplementalPkl => SHA1_URI,
        _ => SHA256_URI,
    }
}

fn x509_data(issuer: &str, serial: &str, cert: Option<&[u8]>, indent: &str) -> String {
    let cert = cert
        .map(|c| {
            format!(
                "{indent}  <ds:X509Certificate>{}</ds:X509Certificate>\n",
                base64::engine::general_purpose::STANDARD.encode(c)
            )
        })
        .unwrap_or_default();
    format!(
        "{indent}<ds:X509Data>\n{indent}  <ds:X509IssuerSerial>\n{indent}    <ds:X509IssuerName>{}</ds:X509IssuerName>\n{indent}    <ds:X509SerialNumber>{serial}</ds:X509SerialNumber>\n{indent}  </ds:X509IssuerSerial>\n{cert}{indent}</ds:X509Data>\n",
        xml_text(issuer)
    )
}

fn xml_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `xml` with a Signer and an unfilled Signature as the last children of
/// its root element, and the XML Signature namespace declared on the root
/// as `ds`.
pub fn with_skeleton(xml: &str, chain: &Chain, doc: Doc) -> String {
    let digest = digest_uri(doc);
    // ST 2067-9:2018 §7.2 Table 2 declares the SCM's Signature in the SCM
    // namespace (of type ds:SignatureType); the others take ds:Signature.
    let sig = match doc {
        Doc::Scm(_) => "Signature",
        _ => "ds:Signature",
    };
    let issuer = &chain.signer.issuer_text;
    let signer = format!(
        "  <Signer>\n{}  </Signer>\n",
        x509_data(issuer, &chain.signer.serial, None, "    ")
    );
    let signature = format!(
        "  <{sig}>\n    <ds:SignedInfo>\n      <ds:CanonicalizationMethod Algorithm=\"{C14N}\"/>\n      <ds:SignatureMethod Algorithm=\"{RSA_SHA256}\"/>\n      <ds:Reference URI=\"\">\n        <ds:Transforms>\n          <ds:Transform Algorithm=\"{ENVELOPED}\"/>\n        </ds:Transforms>\n        <ds:DigestMethod Algorithm=\"{digest}\"/>\n        <ds:DigestValue>{DIGEST_PLACEHOLDER}</ds:DigestValue>\n      </ds:Reference>\n    </ds:SignedInfo>\n    <ds:SignatureValue>{SIGNATURE_PLACEHOLDER}</ds:SignatureValue>\n    <ds:KeyInfo>\n{}{}    </ds:KeyInfo>\n  </{sig}>\n",
        x509_data(issuer, &chain.signer.serial, Some(&chain.signer.der), "      "),
        x509_data(&chain.root.issuer_text, &chain.root.serial, Some(&chain.root.der), "      "),
    );
    let close = xml.rfind("</").expect("a root end tag");
    let mut out = format!("{}{signer}{signature}{}", &xml[..close], &xml[close..]);
    // Declare ds on the root start tag.
    let root = root_start(&out).expect("a root element");
    let end = root + out[root..].find('>').expect("the root start tag ends");
    if !out[root..end].contains("xmlns:ds=") {
        out.insert_str(end, &format!(" xmlns:ds=\"{DSIG_NS}\""));
    }
    out
}

/// The offset of the root element's `<`.
fn root_start(xml: &str) -> Option<usize> {
    let mut i = 0;
    while let Some(off) = xml[i..].find('<') {
        let at = i + off;
        let next = xml.as_bytes().get(at + 1)?;
        if *next != b'?' && *next != b'!' {
            return Some(at);
        }
        i = at + 1;
    }
    None
}

/// The `Algorithm` of the first element named `element` (any prefix).
fn algorithm_of(xml: &str, element: &str) -> Option<String> {
    let toks = tokens(xml);
    toks.iter().find_map(|t| match t {
        Tok::Start { name, attrs, .. } if local(name) == element => attrs
            .iter()
            .find(|(k, _)| *k == "Algorithm")
            .map(|(_, v)| unescape(v)),
        _ => None,
    })
}

/// Fill in the DigestValue and SignatureValue of a document made with
/// [`with_skeleton`] (and edited since), signing with `key`. A value an
/// edit already replaced stays as it is: the DigestValue is then signed as
/// written.
pub fn fill(xml: &str, key: &PrivateKey) -> String {
    let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    let mut xml = xml.to_string();
    if xml.contains(DIGEST_PLACEHOLDER) {
        let doc = canonical(&xml, Select::DocumentWithoutSignature);
        let d = if algorithm_of(&xml, "DigestMethod").as_deref() == Some(SHA1_URI) {
            Sha1::digest(&doc).to_vec()
        } else {
            Sha256::digest(&doc).to_vec()
        };
        xml = xml.replacen(DIGEST_PLACEHOLDER, &b64(&d), 1);
    }
    if xml.contains(SIGNATURE_PLACEHOLDER) {
        let si = canonical(&xml, Select::SignedInfo);
        let sha1 = algorithm_of(&xml, "SignatureMethod").as_deref() == Some(RSA_SHA1);
        xml = xml.replacen(SIGNATURE_PLACEHOLDER, &b64(&rsa_sign(key, sha1, &si)), 1);
    }
    xml
}

// ─── Canonical XML 1.0 (inclusive) for the builder's documents ──────────────

#[derive(Debug)]
enum Tok<'a> {
    Start {
        name: &'a str,
        attrs: Vec<(&'a str, &'a str)>,
        empty: bool,
    },
    End,
    Text(&'a str),
}

fn local(qname: &str) -> &str {
    qname.rsplit(':').next().unwrap_or(qname)
}

/// The elements and text of the root element of `xml` (the builder's
/// documents: no comments, CDATA or DOCTYPE; attributes in double quotes).
fn tokens(xml: &str) -> Vec<Tok<'_>> {
    let mut out = Vec::new();
    let Some(mut i) = root_start(xml) else {
        return out;
    };
    let mut depth = 0usize;
    while i < xml.len() {
        if xml.as_bytes()[i] == b'<' {
            let end = i + xml[i..].find('>').expect("a tag ends");
            let tag = &xml[i + 1..end];
            if let Some(_name) = tag.strip_prefix('/') {
                out.push(Tok::End);
                depth -= 1;
                i = end + 1;
                if depth == 0 {
                    break;
                }
                continue;
            }
            let empty = tag.ends_with('/');
            let body = tag.strip_suffix('/').unwrap_or(tag).trim_end();
            let name_end = body.find(char::is_whitespace).unwrap_or(body.len());
            let name = &body[..name_end];
            let mut attrs = Vec::new();
            let mut rest = body[name_end..].trim_start();
            while !rest.is_empty() {
                let eq = rest.find('=').expect("attribute =");
                let k = rest[..eq].trim();
                let after = rest[eq + 1..].trim_start();
                let q = after.as_bytes()[0] as char;
                let close = after[1..].find(q).expect("attribute value ends") + 1;
                attrs.push((k, &after[1..close]));
                rest = after[close + 1..].trim_start();
            }
            out.push(Tok::Start { name, attrs, empty });
            if empty {
                if depth == 0 {
                    break;
                }
            } else {
                depth += 1;
            }
            i = end + 1;
        } else {
            let end = xml[i..].find('<').map_or(xml.len(), |o| i + o);
            out.push(Tok::Text(&xml[i..end]));
            i = end;
        }
    }
    out
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('&') {
        out.push_str(&rest[..a]);
        let semi = rest[a..].find(';').map(|o| a + o).expect("an entity ends");
        let ent = &rest[a + 1..semi];
        let c = match ent {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            e if e.starts_with("#x") => {
                char::from_u32(u32::from_str_radix(&e[2..], 16).expect("hex")).expect("char")
            }
            e if e.starts_with('#') => char::from_u32(e[1..].parse().expect("dec")).expect("char"),
            e => panic!("entity &{e};"),
        };
        out.push(c);
        rest = &rest[semi + 1..];
    }
    out.push_str(rest);
    out
}

/// What [`canonical`] writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Select {
    /// The document after the enveloped-signature transform: without the
    /// Signature child of the root.
    DocumentWithoutSignature,
    /// The SignedInfo of that Signature, with the namespaces in scope.
    SignedInfo,
}

/// Canonical XML 1.0 (inclusive, without comments) of part of `xml`.
pub fn canonical(xml: &str, select: Select) -> Vec<u8> {
    let toks = tokens(xml);
    let mut out = String::new();
    // Per open element: its in-scope namespaces, the namespaces rendered
    // in the output (the in-scope ones of the nearest output ancestor),
    // its local name, and whether it is output.
    struct Open {
        scope: Vec<(String, String)>,
        rendered: Vec<(String, String)>,
        name: String,
        qname: String,
        output: bool,
        skip: bool,
    }
    let mut stack: Vec<Open> = Vec::new();
    for t in &toks {
        match t {
            Tok::Start { name, attrs, empty } => {
                let parent = stack.last();
                let mut scope = parent.map(|p| p.scope.clone()).unwrap_or_default();
                let mut plain = Vec::new();
                for (k, v) in attrs {
                    let v = unescape(v);
                    if *k == "xmlns" {
                        scope.retain(|(p, _)| !p.is_empty());
                        scope.push((String::new(), v));
                    } else if let Some(p) = k.strip_prefix("xmlns:") {
                        scope.retain(|(q, _)| q != p);
                        scope.push((p.to_string(), v));
                    } else {
                        plain.push((k.to_string(), v));
                    }
                }
                let depth = stack.len();
                let skip = parent.is_some_and(|p| p.skip)
                    || (select == Select::DocumentWithoutSignature
                        && depth == 1
                        && local(name) == "Signature");
                let output = !skip
                    && match select {
                        Select::DocumentWithoutSignature => true,
                        Select::SignedInfo => {
                            parent.is_some_and(|p| p.output)
                                || (depth == 2
                                    && local(name) == "SignedInfo"
                                    && stack[1].name == "Signature")
                        }
                    };
                let parent_rendered = parent
                    .filter(|p| p.output)
                    .map(|p| p.rendered.clone())
                    .unwrap_or_default();
                if output {
                    let mut ns: Vec<(String, String)> = scope
                        .iter()
                        .filter(|(p, u)| {
                            let before = parent_rendered.iter().find(|(q, _)| q == p);
                            match before {
                                Some((_, w)) => w != u,
                                None => !(p.is_empty() && u.is_empty()),
                            }
                        })
                        .cloned()
                        .collect();
                    ns.sort();
                    let uri_of = |k: &str| -> String {
                        match k.split_once(':') {
                            Some((p, _)) => scope
                                .iter()
                                .find(|(q, _)| q == p)
                                .map(|(_, u)| u.clone())
                                .unwrap_or_default(),
                            None => String::new(),
                        }
                    };
                    plain.sort_by_key(|(k, _)| (uri_of(k), local(k).to_string()));
                    out.push('<');
                    out.push_str(name);
                    for (p, u) in &ns {
                        if p.is_empty() {
                            out.push_str(" xmlns=\"");
                        } else {
                            out.push_str(&format!(" xmlns:{p}=\""));
                        }
                        escape_attr(u, &mut out);
                        out.push('"');
                    }
                    for (k, v) in &plain {
                        out.push_str(&format!(" {k}=\""));
                        escape_attr(v, &mut out);
                        out.push('"');
                    }
                    out.push('>');
                    if *empty {
                        out.push_str(&format!("</{name}>"));
                    }
                }
                if !empty {
                    let rendered = if output {
                        scope.clone()
                    } else {
                        parent_rendered
                    };
                    stack.push(Open {
                        scope,
                        rendered,
                        name: local(name).to_string(),
                        qname: name.to_string(),
                        output,
                        skip,
                    });
                }
            }
            Tok::End => {
                let o = stack.pop().expect("an open element");
                if o.output {
                    out.push_str(&format!("</{}>", o.qname));
                }
            }
            Tok::Text(s) => {
                if stack.last().is_some_and(|p| p.output) {
                    for c in unescape(s).chars() {
                        match c {
                            '&' => out.push_str("&amp;"),
                            '<' => out.push_str("&lt;"),
                            '>' => out.push_str("&gt;"),
                            '\r' => out.push_str("&#xD;"),
                            c => out.push(c),
                        }
                    }
                }
            }
        }
    }
    out.into_bytes()
}

fn escape_attr(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            c => out.push(c),
        }
    }
}

/// The certificate edits of `doc` among `edits`.
pub fn edits_of(doc: Doc, edits: &[(Doc, CertEdit)]) -> Vec<&CertEdit> {
    edits
        .iter()
        .filter(|(d, _)| *d == doc)
        .map(|(_, e)| e)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_builds() {
        let t = std::time::Instant::now();
        let c = Chain::build(5, &[]);
        eprintln!("chain in {:?}", t.elapsed());
        assert!(c.signer.der.len() > 500);
        assert_eq!(decimal(&[1, 0]), "256");
    }

    #[test]
    fn canonical_form() {
        let xml = "<?xml version=\"1.0\"?>\n<a xmlns=\"urn:a\" xmlns:ds=\"urn:ds\">\n  <b x=\"1\"/>\n  <ds:Signature>\n    <ds:SignedInfo>\n      <ds:M A=\"&amp;\"/>\n    </ds:SignedInfo>\n  </ds:Signature>\n</a>\n";
        assert_eq!(
            String::from_utf8(canonical(xml, Select::DocumentWithoutSignature)).unwrap(),
            "<a xmlns=\"urn:a\" xmlns:ds=\"urn:ds\">\n  <b x=\"1\"></b>\n  \n</a>"
        );
        assert_eq!(
            String::from_utf8(canonical(xml, Select::SignedInfo)).unwrap(),
            "<ds:SignedInfo xmlns=\"urn:a\" xmlns:ds=\"urn:ds\">\n      <ds:M A=\"&amp;\"></ds:M>\n    </ds:SignedInfo>"
        );
    }
}
