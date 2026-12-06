//! The X.509 side of XML signature verification: reading the certificates
//! of `KeyInfo`, comparing distinguished names (as DER and as RFC 2253
//! text) and serial numbers, and RSA PKCS#1 v1.5 signatures.

use rsa::pkcs1::DecodeRsaPublicKey;
use rsa::{Pkcs1v15Sign, PublicKey};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha384, Sha512};
use x509_cert::der::{self, Decode, Encode, Tag, Tagged};
use x509_cert::name::Name;
use x509_cert::Certificate;

/// A digest algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hash {
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

impl Hash {
    pub(crate) fn digest(self, data: &[u8]) -> Vec<u8> {
        match self {
            Self::Sha1 => Sha1::digest(data).to_vec(),
            Self::Sha256 => Sha256::digest(data).to_vec(),
            Self::Sha384 => Sha384::digest(data).to_vec(),
            Self::Sha512 => Sha512::digest(data).to_vec(),
        }
    }

    fn scheme(self) -> Pkcs1v15Sign {
        match self {
            Self::Sha1 => Pkcs1v15Sign::new::<Sha1>(),
            Self::Sha256 => Pkcs1v15Sign::new::<Sha256>(),
            Self::Sha384 => Pkcs1v15Sign::new::<Sha384>(),
            Self::Sha512 => Pkcs1v15Sign::new::<Sha512>(),
        }
    }
}

/// A certificate of `KeyInfo`.
pub(crate) struct Cert {
    pub cert: Certificate,
    /// The DER of its `tbsCertificate`, as written.
    tbs: Vec<u8>,
}

impl Cert {
    /// Read the base64 text of an `X509Certificate`.
    pub(crate) fn from_base64(text: &str) -> Result<Self, String> {
        use base64::Engine;
        let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let der = base64::engine::general_purpose::STANDARD
            .decode(compact)
            .map_err(|e| format!("its base64 text does not decode ({e})"))?;
        let cert = Certificate::from_der(&der)
            .map_err(|e| format!("it is not a DER X.509 certificate ({e})"))?;
        let tbs = first_inner_tlv(&der)
            .ok_or("its tbsCertificate could not be located")?
            .to_vec();
        Ok(Self { cert, tbs })
    }

    pub(crate) fn issuer(&self) -> &Name {
        self.cert.tbs_certificate().issuer()
    }

    pub(crate) fn subject(&self) -> &Name {
        self.cert.tbs_certificate().subject()
    }

    /// The serial number in decimal.
    pub(crate) fn serial(&self) -> String {
        signed_decimal(self.cert.tbs_certificate().serial_number().as_bytes())
    }

    /// The subject, for messages.
    pub(crate) fn subject_text(&self) -> String {
        self.subject().to_string()
    }

    /// The Public Key Thumbprint of ST 430-2 §5.4: the SHA-1 of the
    /// contents of the subjectPublicKey BIT STRING, in base64.
    pub(crate) fn key_thumbprint(&self) -> String {
        use base64::Engine;
        let spki = self.cert.tbs_certificate().subject_public_key_info();
        base64::engine::general_purpose::STANDARD
            .encode(Sha1::digest(spki.subject_public_key.raw_bytes()))
    }

    /// Whether the keyIdentifier of this certificate's
    /// AuthorityKeyIdentifier names `issuer`: equals its
    /// SubjectKeyIdentifier or, without one, the SHA-1 of its public key
    /// (RFC 5280 §4.2.1.2 method 1). `None` without an
    /// AuthorityKeyIdentifier keyIdentifier.
    pub(crate) fn authority_key_names(&self, issuer: &Cert) -> Option<bool> {
        use x509_cert::ext::pkix::{AuthorityKeyIdentifier, SubjectKeyIdentifier};
        let (_, aki) = self
            .cert
            .tbs_certificate()
            .get_extension::<AuthorityKeyIdentifier>()
            .ok()??;
        let id = aki.key_identifier?;
        let ski = issuer
            .cert
            .tbs_certificate()
            .get_extension::<SubjectKeyIdentifier>()
            .ok()
            .flatten()
            .map(|(_, s)| s.0.as_bytes().to_vec());
        let spki = issuer.cert.tbs_certificate().subject_public_key_info();
        let computed = Sha1::digest(spki.subject_public_key.raw_bytes()).to_vec();
        Some(ski.as_deref() == Some(id.as_bytes()) || computed == id.as_bytes())
    }

    /// The DER of the serial number, as written.
    pub(crate) fn serial_bytes(&self) -> &[u8] {
        self.cert.tbs_certificate().serial_number().as_bytes()
    }

    /// The RSA public key of the subject.
    pub(crate) fn rsa_key(&self) -> Result<PublicKey, String> {
        let spki = self.cert.tbs_certificate().subject_public_key_info();
        if spki.algorithm.oid.to_string() != RSA_ENCRYPTION {
            return Err(format!(
                "its public key is not an RSA key (algorithm {})",
                spki.algorithm.oid
            ));
        }
        PublicKey::from_pkcs1_der(spki.subject_public_key.raw_bytes())
            .map_err(|e| format!("its RSA public key could not be read ({e})"))
    }

    /// Whether `issuer`'s key verifies the signature of this certificate;
    /// `Err` when that cannot be checked (algorithm, key).
    pub(crate) fn signed_by(&self, issuer: &Cert) -> Result<bool, String> {
        let oid = self.cert.signature_algorithm().oid.to_string();
        let hash = match oid.as_str() {
            "1.2.840.113549.1.1.5" => Hash::Sha1,
            "1.2.840.113549.1.1.11" => Hash::Sha256,
            "1.2.840.113549.1.1.12" => Hash::Sha384,
            "1.2.840.113549.1.1.13" => Hash::Sha512,
            _ => {
                return Err(format!(
                    "its signature algorithm {oid} is not one imferno verifies"
                ))
            }
        };
        let key = issuer.rsa_key()?;
        let sig = self.cert.signature().raw_bytes();
        Ok(verify_pkcs1(&key, hash, &self.tbs, sig))
    }
}

pub(crate) const RSA_ENCRYPTION: &str = "1.2.840.113549.1.1.1";

/// Whether `sig` is the RSA PKCS#1 v1.5 signature with `hash` of
/// `message` under `key`.
pub(crate) fn verify_pkcs1(key: &PublicKey, hash: Hash, message: &[u8], sig: &[u8]) -> bool {
    key.verify(hash.scheme(), &hash.digest(message), sig)
        .is_ok()
}

/// The second TLV of the DER `SEQUENCE` `der` (its first element), whole.
fn first_inner_tlv(der: &[u8]) -> Option<&[u8]> {
    fn header(b: &[u8]) -> Option<(usize, usize)> {
        let first = *b.get(1)?;
        if first < 0x80 {
            return Some((2, first as usize));
        }
        let n = (first & 0x7f) as usize;
        if n == 0 || n > 4 {
            return None;
        }
        let len = b
            .get(2..2 + n)?
            .iter()
            .fold(0usize, |acc, &x| (acc << 8) | x as usize);
        Some((2 + n, len))
    }
    let (outer, _) = header(der)?;
    let inner = der.get(outer..)?;
    let (h, len) = header(inner)?;
    inner.get(..h.checked_add(len)?)
}

/// A two's complement big-endian integer in decimal.
fn signed_decimal(bytes: &[u8]) -> String {
    let negative = bytes.first().is_some_and(|b| b & 0x80 != 0);
    let mut mag: Vec<u8> = if negative {
        // Two's complement: invert and add one.
        let mut v: Vec<u8> = bytes.iter().map(|b| !b).collect();
        for b in v.iter_mut().rev() {
            let (s, carry) = b.overflowing_add(1);
            *b = s;
            if !carry {
                break;
            }
        }
        v
    } else {
        bytes.to_vec()
    };
    let mut digits = Vec::new();
    while mag.iter().any(|&b| b != 0) {
        let mut rem = 0u32;
        for b in mag.iter_mut() {
            let cur = (rem << 8) | u32::from(*b);
            *b = (cur / 10) as u8;
            rem = cur % 10;
        }
        digits.push(b'0' + rem as u8);
    }
    if digits.is_empty() {
        return "0".into();
    }
    if negative {
        digits.push(b'-');
    }
    digits.reverse();
    String::from_utf8(digits).unwrap_or_default()
}

/// The decimal text of an `X509SerialNumber` in canonical form (no sign
/// for positive numbers, no leading zeros), or `None` when it is not an
/// integer.
pub(crate) fn canonical_serial(text: &str) -> Option<String> {
    let t = text.trim();
    let (neg, digits) = match t.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let digits = digits.trim_start_matches('0');
    Some(match (digits.is_empty(), neg) {
        (true, _) => "0".into(),
        (false, true) => format!("-{digits}"),
        (false, false) => digits.to_string(),
    })
}

/// The text of a directory string value, or `None` for another type.
fn value_text(any: &der::Any) -> Option<String> {
    let v = any.value();
    match any.tag() {
        Tag::Utf8String | Tag::PrintableString | Tag::Ia5String | Tag::VisibleString => {
            std::str::from_utf8(v).ok().map(str::to_string)
        }
        Tag::TeletexString => Some(v.iter().map(|&b| b as char).collect()),
        Tag::BmpString => {
            let units: Vec<u16> = v
                .chunks(2)
                .map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)]))
                .collect();
            String::from_utf16(&units).ok()
        }
        // UniversalString (tag 28), which `der` has no variant for.
        _ if any.tag().number().value() == 28 => v
            .chunks(4)
            .map(|c| {
                let mut b = [0u8; 4];
                b[..c.len()].copy_from_slice(c);
                char::from_u32(u32::from_be_bytes(b))
            })
            .collect(),
        _ => None,
    }
}

/// Values compared the lenient way: surrounding white space dropped,
/// inner runs of it as one space, ASCII case ignored.
fn same_text(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    norm(a).eq_ignore_ascii_case(&norm(b))
}

/// Whether two attribute values are the same: as [`same_text`] for
/// directory strings, as DER otherwise.
fn same_value(a: &der::Any, b: &der::Any) -> bool {
    match (value_text(a), value_text(b)) {
        (Some(s), Some(t)) => same_text(&s, &t),
        _ => a == b,
    }
}

/// Whether each element of `a` pairs with its own element of `b`
/// (`a.len() == b.len()`): the same multiset under `eq`. Greedy pairing
/// finds such a bijection whenever one exists, as `eq` is an equivalence
/// (equal after normalization).
fn same_multiset<A, B>(a: &[A], b: &[B], eq: impl Fn(&A, &B) -> bool) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut used = vec![false; b.len()];
    a.iter()
        .all(|x| match (0..b.len()).find(|&j| !used[j] && eq(x, &b[j])) {
            Some(j) => {
                used[j] = true;
                true
            }
            None => false,
        })
}

/// Whether two names are the same: equal DER, or the same relative
/// distinguished names in the same order, each the same multiset of
/// attributes with values compared as [`same_text`].
pub(crate) fn names_equal(a: &Name, b: &Name) -> bool {
    if a.to_der().ok() == b.to_der().ok() {
        return true;
    }
    let rdns_a: Vec<_> = a.iter_rdn().collect();
    let rdns_b: Vec<_> = b.iter_rdn().collect();
    rdns_a.len() == rdns_b.len()
        && rdns_a.iter().zip(&rdns_b).all(|(x, y)| {
            let x: Vec<_> = x.iter().collect();
            let y: Vec<_> = y.iter().collect();
            same_multiset(&x, &y, |av, bv| {
                av.oid == bv.oid && same_value(&av.value, &bv.value)
            })
        })
}

/// One attribute of an RFC 2253 name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DnAttr {
    /// The attribute type: a dotted OID, or the keyword (upper case) when
    /// imferno does not know its OID.
    pub ty: String,
    pub value: DnValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DnValue {
    Text(String),
    /// `#hex`: the DER of the value.
    Der(Vec<u8>),
}

/// The OID of an attribute type keyword (RFC 2253 §2.3 and the LDAP
/// attribute types of RFC 4519 and RFC 2985 that certificates use).
fn keyword_oid(k: &str) -> Option<&'static str> {
    Some(match k.to_ascii_uppercase().as_str() {
        "CN" | "COMMONNAME" => "2.5.4.3",
        "SN" | "SURNAME" => "2.5.4.4",
        "SERIALNUMBER" => "2.5.4.5",
        "C" | "COUNTRYNAME" => "2.5.4.6",
        "L" | "LOCALITYNAME" => "2.5.4.7",
        "ST" | "STATEORPROVINCENAME" => "2.5.4.8",
        "STREET" | "STREETADDRESS" => "2.5.4.9",
        "O" | "ORGANIZATIONNAME" => "2.5.4.10",
        "OU" | "ORGANIZATIONALUNITNAME" => "2.5.4.11",
        "TITLE" => "2.5.4.12",
        "GN" | "GIVENNAME" => "2.5.4.42",
        "INITIALS" => "2.5.4.43",
        "GENERATIONQUALIFIER" => "2.5.4.44",
        "DNQUALIFIER" => "2.5.4.46",
        "PSEUDONYM" => "2.5.4.65",
        "DC" | "DOMAINCOMPONENT" => "0.9.2342.19200300.100.1.25",
        "UID" | "USERID" => "0.9.2342.19200300.100.1.1",
        "EMAILADDRESS" | "E" => "1.2.840.113549.1.9.1",
        _ => return None,
    })
}

/// Parse the RFC 2253 string form of a distinguished name into its
/// relative distinguished names, most significant first (the order of the
/// DER), each a set of attributes.
///
/// The grammar of RFC 2253 §3, with what §4 lets readers accept: spaces
/// around `,`, `;`, `+` and `=`, `;` as a separator, an `OID.` prefix and
/// quoted values; and, as RFC 4514, `=` and a `#` inside a value without a
/// `\`.
pub(crate) fn parse_rfc2253(s: &str) -> Result<Vec<Vec<DnAttr>>, String> {
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut rdns: Vec<Vec<DnAttr>> = Vec::new();
    let skip_sp = |i: &mut usize| {
        while chars.get(*i) == Some(&' ') {
            *i += 1;
        }
    };
    skip_sp(&mut i);
    if i == chars.len() {
        return Ok(rdns);
    }
    let mut rdn = Vec::new();
    loop {
        // Attribute type.
        skip_sp(&mut i);
        let start = i;
        while chars
            .get(i)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '.')
        {
            i += 1;
        }
        let ty_text: String = chars[start..i].iter().collect();
        let ty_text = match ty_text
            .strip_prefix("OID.")
            .or_else(|| ty_text.strip_prefix("oid."))
        {
            Some(t) => t.to_string(),
            None => ty_text,
        };
        let ty = if !ty_text.is_empty() && ty_text.chars().all(|c| c.is_ascii_digit() || c == '.') {
            if ty_text.split('.').any(str::is_empty) {
                return Err(format!("'{ty_text}' is not an OID"));
            }
            ty_text.clone()
        } else if ty_text.starts_with(|c: char| c.is_ascii_alphabetic()) && !ty_text.contains('.') {
            keyword_oid(&ty_text)
                .map(str::to_string)
                .unwrap_or_else(|| ty_text.to_ascii_uppercase())
        } else {
            return Err(format!("no attribute type at position {}", start + 1));
        };
        skip_sp(&mut i);
        if chars.get(i) != Some(&'=') {
            return Err(format!("no '=' after the attribute type '{ty_text}'"));
        }
        i += 1;
        skip_sp(&mut i);
        // Attribute value.
        let value = if chars.get(i) == Some(&'#') {
            i += 1;
            let start = i;
            while chars.get(i).is_some_and(char::is_ascii_hexdigit) {
                i += 1;
            }
            let hex: String = chars[start..i].iter().collect();
            if hex.is_empty() || !hex.len().is_multiple_of(2) {
                return Err("a '#' value is not an even number of hex digits".into());
            }
            DnValue::Der(
                (0..hex.len())
                    .step_by(2)
                    .map(|k| u8::from_str_radix(&hex[k..k + 2], 16).unwrap_or(0))
                    .collect(),
            )
        } else if chars.get(i) == Some(&'"') {
            i += 1;
            let mut bytes = Vec::new();
            loop {
                match chars.get(i) {
                    None => return Err("a quoted value is not closed".into()),
                    Some('"') => {
                        i += 1;
                        break;
                    }
                    Some('\\') => {
                        i += 1;
                        escaped(&chars, &mut i, &mut bytes)?;
                    }
                    Some(c) => {
                        push_char(*c, &mut bytes);
                        i += 1;
                    }
                }
            }
            DnValue::Text(String::from_utf8(bytes).map_err(|_| "an escape is not UTF-8")?)
        } else {
            let mut bytes = Vec::new();
            // Bytes up to here are escaped spaces or other characters, which
            // trailing-space trimming keeps.
            let mut keep = 0;
            while let Some(&c) = chars.get(i) {
                match c {
                    ',' | ';' | '+' => break,
                    '\\' => {
                        i += 1;
                        escaped(&chars, &mut i, &mut bytes)?;
                        keep = bytes.len();
                    }
                    // RFC 2253 §2.4 escapes these on output; '=' and a '#'
                    // that does not start the value are left as they are
                    // (as RFC 4514 later allowed): a base64 dnQualifier
                    // ends in '='.
                    '<' | '>' | '"' => return Err(format!("'{c}' in a value is not escaped")),
                    c => {
                        push_char(c, &mut bytes);
                        i += 1;
                        if c != ' ' {
                            keep = bytes.len();
                        }
                    }
                }
            }
            bytes.truncate(keep);
            DnValue::Text(String::from_utf8(bytes).map_err(|_| "an escape is not UTF-8")?)
        };
        rdn.push(DnAttr { ty, value });
        skip_sp(&mut i);
        match chars.get(i) {
            None => {
                rdns.push(rdn);
                break;
            }
            Some('+') => i += 1,
            Some(',' | ';') => {
                rdns.push(std::mem::take(&mut rdn));
                i += 1;
            }
            Some(c) => return Err(format!("unexpected '{c}'")),
        }
    }
    rdns.reverse();
    Ok(rdns)
}

fn push_char(c: char, bytes: &mut Vec<u8>) {
    let mut b = [0u8; 4];
    bytes.extend_from_slice(c.encode_utf8(&mut b).as_bytes());
}

/// The character after a `\`: a special character or a pair of hex
/// digits (one byte of UTF-8).
fn escaped(chars: &[char], i: &mut usize, bytes: &mut Vec<u8>) -> Result<(), String> {
    match chars.get(*i) {
        Some(&c @ (',' | '=' | '+' | '<' | '>' | '#' | ';' | '\\' | '"' | ' ')) => {
            push_char(c, bytes);
            *i += 1;
            Ok(())
        }
        Some(h) if h.is_ascii_hexdigit() => {
            let lo = chars
                .get(*i + 1)
                .filter(|c| c.is_ascii_hexdigit())
                .ok_or("a '\\' is followed by one hex digit")?;
            let byte = u8::from_str_radix(&format!("{h}{lo}"), 16).unwrap_or(0);
            bytes.push(byte);
            *i += 2;
            Ok(())
        }
        _ => Err("a '\\' escapes nothing".into()),
    }
}

/// Whether the parsed RFC 2253 name `dn` is `name`; `None` when a keyword
/// of `dn` has no OID imferno knows, so the two cannot be compared.
pub(crate) fn dn_matches(dn: &[Vec<DnAttr>], name: &Name) -> Option<bool> {
    if dn.iter().flatten().any(|a| !a.ty.contains('.')) {
        return None;
    }
    let rdns: Vec<_> = name.iter_rdn().collect();
    if rdns.len() != dn.len() {
        return Some(false);
    }
    Some(rdns.iter().zip(dn).all(|(rdn, attrs)| {
        let rdn: Vec<_> = rdn.iter().collect();
        same_multiset(attrs, &rdn, |a, atv| {
            atv.oid.to_string() == a.ty
                && match &a.value {
                    DnValue::Der(der) => atv.value.to_der().ok().as_ref() == Some(der),
                    DnValue::Text(t) => value_text(&atv.value).is_some_and(|v| same_text(&v, t)),
                }
        })
    }))
}

/// The attribute types of the RFC 2253 §2.3 table, which a converter
/// writes by keyword (RFC 4514 §3 has the same nine).
const RFC2253_KEYWORDS: &[(&str, &str)] = &[
    ("CN", "2.5.4.3"),
    ("L", "2.5.4.7"),
    ("ST", "2.5.4.8"),
    ("O", "2.5.4.10"),
    ("OU", "2.5.4.11"),
    ("C", "2.5.4.6"),
    ("STREET", "2.5.4.9"),
    ("DC", "0.9.2342.19200300.100.1.25"),
    ("UID", "0.9.2342.19200300.100.1.1"),
];

/// The text a strict-form check compares a name with: what the XML
/// Signature version an edition cites points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NameForm {
    /// XML Signature 1.0 (ST 2067-2:2013, 2016): RFC 2253 §2, and control
    /// characters escaped as XML Signature 1.0 §4.4.4 adds.
    Rfc2253,
    /// XML Signature 1.1 (ST 2067-2:2020): RFC 4514 §3, as its §4.5.4
    /// points; only NUL needs an escape (RFC 4514 §2.4).
    Rfc4514,
}

/// How the RFC 2253 string `s`, which [`dn_matches`] found to name
/// `name`, is written otherwise than a converter writes `name` under
/// `form`; empty when it is written that way, or when a part cannot be
/// compared.
///
/// Reported are only the points the readings agree on: spaces around
/// `,`, `+` and `=`; `;` between RDNs; quoted values; an `OID.` prefix; a
/// type of the §2.3 table written as an OID; a type written as an OID
/// whose value is not `#` and hex BER (RFC 2253 §2.4, RFC 4514 §2.4); a
/// value that differs from the certificate's in case or spaces; and a
/// control character left unescaped (under [`NameForm::Rfc2253`] any
/// ASCII control character, as XML Signature 1.0 escapes them; under
/// [`NameForm::Rfc4514`] only NUL). Not reported: the case of a keyword,
/// how a type outside the §2.3 table is written (keyword or OID), `=` in
/// a value with or without `\`, a trailing space escaped as `\ ` or
/// `\20`, other characters escaped that need not be, and a `#` value
/// after a keyword.
pub(crate) fn strict_form_problems(s: &str, name: &Name, form: NameForm) -> Vec<String> {
    let (rfc, table, oid_value) = match form {
        NameForm::Rfc2253 => ("RFC 2253 §2", "RFC 2253 §2.3", "RFC 2253 §2.4"),
        NameForm::Rfc4514 => ("RFC 4514 §3", "RFC 4514 §3", "RFC 4514 §2.4"),
    };
    let mut problems: Vec<String> = Vec::new();
    let mut note = |p: String| {
        if !problems.contains(&p) {
            problems.push(p);
        }
    };
    // Split at the separators, escapes kept.
    let chars: Vec<char> = s.chars().collect();
    let mut rdns: Vec<Vec<Vec<char>>> = Vec::new();
    let mut rdn: Vec<Vec<char>> = Vec::new();
    let mut cur: Vec<char> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => {
                cur.extend(chars.get(i..(i + 2).min(chars.len())).unwrap_or(&[]));
                i += 2;
                continue;
            }
            '"' => {
                note(format!("a value is in quotes, which {rfc} does not write"));
                return problems;
            }
            ';' => {
                note(format!("';' separates two RDNs where {rfc} writes ','"));
                rdn.push(std::mem::take(&mut cur));
                rdns.push(std::mem::take(&mut rdn));
            }
            ',' => {
                rdn.push(std::mem::take(&mut cur));
                rdns.push(std::mem::take(&mut rdn));
            }
            '+' => rdn.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
        i += 1;
    }
    rdn.push(cur);
    rdns.push(rdn);
    rdns.reverse();
    let spaces = format!("a space next to ',', '+' or '=', which {rfc} does not write");

    // Each attribute: its OID and, for a string value, the value.
    let mut parsed: Vec<Vec<(String, Option<String>)>> = Vec::new();
    for rdn in &rdns {
        let mut attrs = Vec::new();
        for ava in rdn {
            let mut k = 0;
            while k < ava.len() && ava[k] != '=' {
                k += if ava[k] == '\\' { 2 } else { 1 };
            }
            if k >= ava.len() {
                return Vec::new();
            }
            let ty_raw: String = ava[..k].iter().collect();
            let val_raw = &ava[k + 1..];
            if ty_raw.trim() != ty_raw || val_raw.first() == Some(&' ') {
                note(spaces.clone());
            }
            let mut ty = ty_raw.trim();
            if let Some(t) = ty.strip_prefix("OID.").or_else(|| ty.strip_prefix("oid.")) {
                note(format!(
                    "the attribute type {ty} has an 'OID.' prefix, which {table} does not write"
                ));
                ty = t;
            }
            let by_oid = ty.chars().all(|c| c.is_ascii_digit() || c == '.');
            let oid = if by_oid {
                if let Some((kw, _)) = RFC2253_KEYWORDS.iter().find(|(_, o)| *o == ty) {
                    note(format!(
                        "the attribute type {ty} is written as an OID where {table} writes {kw}"
                    ));
                }
                ty.to_string()
            } else {
                match keyword_oid(ty) {
                    Some(o) => o.to_string(),
                    None => return Vec::new(),
                }
            };
            // The value, unescaped; leading and trailing spaces that are not
            // escaped are not part of it.
            let mut start = 0;
            while val_raw.get(start) == Some(&' ') {
                start += 1;
            }
            let mut end = val_raw.len();
            while end > start && val_raw[end - 1] == ' ' && !escaped_at(val_raw, end - 1) {
                end -= 1;
            }
            if end < val_raw.len() {
                note(spaces.clone());
            }
            let v = &val_raw[start..end];
            if v.first() == Some(&'#') {
                attrs.push((oid, None));
                continue;
            }
            if by_oid {
                note(format!(
                    "the attribute type {ty} is written as an OID with a value that is not '#' and hex BER, as {oid_value} writes it"
                ));
            }
            let mut bytes = Vec::new();
            let mut j = 0;
            while j < v.len() {
                if v[j] == '\\' {
                    j += 1;
                    if escaped(v, &mut j, &mut bytes).is_err() {
                        return Vec::new();
                    }
                } else {
                    let must_escape = match form {
                        NameForm::Rfc2253 => v[j].is_ascii_control(),
                        NameForm::Rfc4514 => v[j] == '\0',
                    };
                    if must_escape {
                        let by = match form {
                            NameForm::Rfc2253 => "as XML Signature escapes it",
                            NameForm::Rfc4514 => "as RFC 4514 §2.4 escapes it",
                        };
                        note(format!(
                            "the control character U+{:04X} is not escaped {by} (\\{:02X})",
                            v[j] as u32, v[j] as u32
                        ));
                    }
                    push_char(v[j], &mut bytes);
                    j += 1;
                }
            }
            let Ok(text) = String::from_utf8(bytes) else {
                return Vec::new();
            };
            attrs.push((oid, Some(text)));
        }
        parsed.push(attrs);
    }

    let cert_rdns: Vec<_> = name.iter_rdn().collect();
    if cert_rdns.len() != parsed.len() {
        return Vec::new();
    }
    for (rdn, attrs) in cert_rdns.iter().zip(&parsed) {
        for (oid, text) in attrs {
            let Some(text) = text else { continue };
            let same_type: Vec<_> = rdn.iter().filter(|a| a.oid.to_string() == *oid).collect();
            if same_type
                .iter()
                .any(|a| value_text(&a.value).as_deref() == Some(text.as_str()))
            {
                continue;
            }
            if let Some(cert) = same_type
                .iter()
                .filter_map(|a| value_text(&a.value))
                .find(|v| same_text(v, text))
            {
                note(format!(
                    "the value '{text}' is written otherwise than the certificate's '{cert}'"
                ));
            }
        }
    }
    problems
}

/// Whether the character at `k` of a value is escaped: preceded by an odd
/// number of `\`.
fn escaped_at(v: &[char], k: usize) -> bool {
    v[..k].iter().rev().take_while(|c| **c == '\\').count() % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_serials() {
        assert_eq!(signed_decimal(&[0x00]), "0");
        assert_eq!(signed_decimal(&[0x10, 0x01]), "4097");
        assert_eq!(signed_decimal(&[0xff]), "-1");
        assert_eq!(signed_decimal(&[0x80]), "-128");
        assert_eq!(
            signed_decimal(&[
                0x01, 0x8e, 0xe9, 0x0f, 0xf6, 0xc3, 0x73, 0xe0, 0xee, 0x4e, 0x3f, 0x0a, 0xd2
            ]),
            "123456789012345678901234567890"
        );
        assert_eq!(canonical_serial(" +007 ").as_deref(), Some("7"));
        assert_eq!(canonical_serial("-0").as_deref(), Some("0"));
        assert_eq!(canonical_serial("12a"), None);
    }

    #[test]
    fn rfc2253_names() {
        let dn = parse_rfc2253("dnQualifier=abc\\+/=,CN=.root, O=a\\, b + OU=x;C=NL").unwrap();
        // Most significant first.
        assert_eq!(dn.len(), 4);
        assert_eq!(dn[0][0].ty, "2.5.4.6");
        assert_eq!(dn[1].len(), 2);
        assert_eq!(dn[1][0].value, DnValue::Text("a, b".into()));
        assert_eq!(dn[3][0].ty, "2.5.4.46");
        assert_eq!(dn[3][0].value, DnValue::Text("abc+/=".into()));
        assert_eq!(
            parse_rfc2253("CN=Lu\\C4\\8Di\\C4\\87").unwrap()[0][0].value,
            DnValue::Text("Lučić".into())
        );
        assert_eq!(
            parse_rfc2253("1.3.6.1.4.1.1466.0=#04024869").unwrap()[0][0].value,
            DnValue::Der(vec![4, 2, 0x48, 0x69])
        );
        assert_eq!(parse_rfc2253("").unwrap(), Vec::<Vec<DnAttr>>::new());
        assert_eq!(
            parse_rfc2253("CN=\"a,b\"").unwrap()[0][0].value,
            DnValue::Text("a,b".into())
        );
        assert_eq!(
            parse_rfc2253("CN=a\\ ").unwrap()[0][0].value,
            DnValue::Text("a ".into())
        );
        for bad in [
            "CN", "CN=a<b", "=a", "CN=a,", "CN=#abc", "CN=a\\", "1..2=a", "C N=a",
        ] {
            assert!(parse_rfc2253(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn strict_rfc2253_form() {
        use std::str::FromStr;
        let name = Name::from_str("dnQualifier=ab/c=,CN=.Root,O=a\\, b+OU=x,C=NL").unwrap();
        let problems = |s: &str| {
            let dn = parse_rfc2253(s).unwrap();
            assert_eq!(dn_matches(&dn, &name), Some(true), "{s}");
            strict_form_problems(s, &name, NameForm::Rfc2253)
        };
        // As a converter writes it, with what the readings leave open: the
        // case of a keyword, '=' escaped or not, other characters escaped,
        // the members of a multi-valued RDN in either order.
        for ok in [
            "dnQualifier=ab/c=,CN=.Root,O=a\\, b+OU=x,C=NL",
            "dnqualifier=ab/c\\=,cn=.Root,OU=x+O=a\\2C b,C=NL",
        ] {
            assert_eq!(problems(ok), Vec::<String>::new(), "{ok}");
        }
        // A type outside the §2.3 table as an OID, its value as '#' and
        // hex BER (RFC 2253 §2.4); with a plain string, not strict.
        assert_eq!(
            strict_form_problems(
                "2.5.4.46=#130561622f633d,CN=.Root,O=a\\, b+OU=x,C=NL",
                &name,
                NameForm::Rfc2253
            ),
            Vec::<String>::new()
        );
        for (loose, why) in [
            (
                "dnQualifier=ab/c=, CN=.Root,O=a\\, b+OU=x,C=NL",
                "a space next to",
            ),
            (
                "dnQualifier = ab/c=,CN=.Root,O=a\\, b+OU=x,C=NL",
                "a space next to",
            ),
            (
                "dnQualifier=ab/c=,CN=.Root,O=a\\, b + OU=x,C=NL",
                "a space next to",
            ),
            (
                "dnQualifier=ab/c=;CN=.Root,O=a\\, b+OU=x,C=NL",
                "';' separates",
            ),
            (
                "dnQualifier=ab/c=,CN=.Root,O=\"a, b\"+OU=x,C=NL",
                "in quotes",
            ),
            (
                "dnQualifier=ab/c=,OID.CN=.Root,O=a\\, b+OU=x,C=NL",
                "'OID.' prefix",
            ),
            (
                "2.5.4.46=ab/c=,CN=.Root,O=a\\, b+OU=x,C=NL",
                "not '#' and hex BER, as RFC 2253 §2.4",
            ),
            (
                "dnQualifier=ab/c=,CN=.ROOT,O=a\\, b+OU=x,C=NL",
                "the value '.ROOT'",
            ),
            (
                "dnQualifier=ab/c=,CN=.Root,O=a\\,  b+OU=x,C=NL",
                "the value 'a,  b'",
            ),
        ] {
            let found = problems(loose);
            assert!(
                found.len() == 1 && found[0].contains(why),
                "{loose}: {found:?}"
            );
        }
        // A §2.3 type as an OID with a string value: both.
        let found = problems("dnQualifier=ab/c=,2.5.4.3=.Root,O=a\\, b+OU=x,C=NL");
        assert!(
            found.len() == 2
                && found[0].contains("where RFC 2253 §2.3 writes CN")
                && found[1].contains("not '#' and hex BER"),
            "{found:?}"
        );
        // A control character, unescaped.
        let tab = Name::from_str("CN=a\\09b").unwrap();
        let found = strict_form_problems("CN=a\tb", &tab, NameForm::Rfc2253);
        assert!(found.len() == 1 && found[0].contains("U+0009"), "{found:?}");
        assert_eq!(
            strict_form_problems("CN=a\\09b", &tab, NameForm::Rfc2253),
            Vec::<String>::new()
        );
    }

    #[test]
    fn strict_rfc4514_form() {
        use std::str::FromStr;
        // XML Signature 1.1 points to RFC 4514, which needs an escape only
        // for NUL among the control characters (§2.4).
        let tab = Name::from_str("CN=a\\09b").unwrap();
        assert_eq!(
            strict_form_problems("CN=a\tb", &tab, NameForm::Rfc4514),
            Vec::<String>::new()
        );
        let nul = Name::from_str("CN=a\\00b").unwrap();
        let found = strict_form_problems("CN=a\0b", &nul, NameForm::Rfc4514);
        assert!(
            found.len() == 1 && found[0].contains("U+0000") && found[0].contains("RFC 4514 §2.4"),
            "{found:?}"
        );
        assert_eq!(
            strict_form_problems("CN=a\\00b", &nul, NameForm::Rfc4514),
            Vec::<String>::new()
        );
        // The other points as under RFC 2253, cited from RFC 4514.
        let name = Name::from_str("CN=.Root,C=NL").unwrap();
        for (loose, why) in [
            ("CN=.Root, C=NL", "which RFC 4514 §3 does not write"),
            ("CN=.Root;C=NL", "where RFC 4514 §3 writes ','"),
            ("CN=\".Root\",C=NL", "which RFC 4514 §3 does not write"),
            ("2.5.4.3=.Root,C=NL", "where RFC 4514 §3 writes CN"),
            ("2.5.4.3=.Root,C=NL", "as RFC 4514 §2.4 writes it"),
        ] {
            let found = strict_form_problems(loose, &name, NameForm::Rfc4514);
            assert!(found.iter().any(|p| p.contains(why)), "{loose}: {found:?}");
        }
    }
}
