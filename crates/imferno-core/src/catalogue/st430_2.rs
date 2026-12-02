//! Rule table: SMPTE ST 430-2 (D-Cinema Operations — Digital Certificate),
//! the certificate profile ST 2067-2 requires of the certificates that sign
//! IMF documents.
//!
//! ST 2067-2 §6.10 (the certificate used to sign a CPL; 2020: also a
//! Sidecar Composition Map) and §7.3 (2013) / §7.3.2 (2016, 2020: every
//! certificate of the Packing List signer's chain) require conformance to
//! ST 430-2: ST 2067-2:2013 and 2016 reference ST 430-2:2006, ST
//! 2067-2:2020 references ST 430-2:2017. Each finding names that clause
//! in its `certificate_profile_of` context.
//!
//! Only what the certificates in KeyInfo show is checked. The validation
//! context of §6.1 (trusted roots, revoked certificates and keys, a desired
//! role, an effective time, a minimum chain length) is not in the files, so
//! rules 9, 12, 16 and 19 of §6.2 are not checked. Uniqueness of serial
//! numbers per issuer and of subject names is checked among the
//! certificates of the package's signatures; it can't be checked beyond
//! this package, nor can that an OrganizationName is unique among vendors.
//! Every row checked against the text of its edition.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::{May, Shall};
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 430-2 (Digital Certificate) imferno knows.
    pub enum St430_2Edition for Spec::St430_2 {
        V2006 => "2006",
        V2017 => "2017",
    }
}

type E = St430_2Edition;

/// The scope note every row ends with.
macro_rules! scope {
    () => {
        " Applied to the certificate that signed a CPL (ST 2067-2 §6.10; 2020: also a Sidecar Composition Map) and to every certificate of the Packing List signer's chain (ST 2067-2:2013 §7.3, 2016 and 2020 §7.3.2), as far as KeyInfo holds them; ST 2067-2:2013 and 2016 reference this standard's 2006 edition, 2020 its 2017 edition."
    };
}

/// A certificate is not an X.509 version 3 certificate (§5.2).
pub static CertificateNotVersion3: Rule<E> = Rule {
    name: "CertificateNotVersion3",
    category: Category::Security,
    description: "A certificate of the signer is not an X.509 version 3 certificate (§5.2).",
    example: Some("Version: 1 (0x0)"),
    editions: &[
        checked(E::V2006, "5.2", Shall).interpret(
            concat!(
                "Table 2, Version: shall indicate X.509 version 3 (§6.2 rule 2).",
                scope!()
            ),
            None,
        ),
        checked(E::V2017, "5.2", Shall).interpret(
            concat!(
                "Table 2, Version: shall indicate X.509 version 3 (§6.2 rule 2).",
                scope!()
            ),
            None,
        ),
    ],
};

/// A certificate is not signed with sha256WithRSAEncryption, or its signature algorithm inside and outside the signed part differ (§5.2).
pub static CertificateSignatureAlgorithm: Rule<E> = Rule {
    name: "CertificateSignatureAlgorithm",
    category: Category::Security,
    description: "A certificate of the signer is not signed with sha256WithRSAEncryption, or the signature algorithm inside and outside its signed part differ (§5.2).",
    example: Some("Signature Algorithm: sha1WithRSAEncryption"),
    editions: &[
        checked(E::V2006, "5.2", Shall).interpret(concat!("Table 2, SignatureAlgorithm and Signature: both shall be sha256WithRSAEncryption (§6.2 rule 10: and match). The chain is still walked with other RSA algorithms, so the rest of it is checked.", scope!()), None),
        checked(E::V2017, "5.2", Shall).interpret(concat!("Table 2, SignatureAlgorithm and Signature: both shall be sha256WithRSAEncryption (§6.2 rule 10: and match). The chain is still walked with other RSA algorithms, so the rest of it is checked.", scope!()), None),
    ],
};

/// The public key of a certificate is not a 2048-bit RSA key with public exponent 65537 (§5.2).
pub static CertificatePublicKey: Rule<E> = Rule {
    name: "CertificatePublicKey",
    category: Category::Security,
    description: "The public key of a certificate of the signer is not an RSA key with a 2048-bit modulus and public exponent 65537 (§5.2).",
    example: Some("Public-Key: (1024 bit), Exponent: 3"),
    editions: &[
        checked(E::V2006, "5.2", Shall).interpret(concat!("Table 2, SubjectPublicKeyInfo (§6.2 rule 11).", scope!()), None),
        checked(E::V2017, "5.2", Shall).interpret(concat!("Table 2, SubjectPublicKeyInfo (§6.2 rule 11).", scope!()), None),
    ],
};

/// The serial number of a certificate is negative or longer than 64 bits (§5.2).
pub static CertificateSerialNumber: Rule<E> = Rule {
    name: "CertificateSerialNumber",
    category: Category::Security,
    description: "The serial number of a certificate of the signer is not an unsigned integer of 64 bits or less (§5.2).",
    example: Some("Serial Number: 01:8e:e9:0f:f6:c3:73:e0:ee:4e:3f:0a:d2 (97 bits)"),
    editions: &[
        checked(E::V2006, "5.2", Shall).interpret(concat!("Table 2, SerialNumber. §6.2 says devices need not check this, but it is a requirement on the certificate. That serial numbers are unique per issuer is CertificateNotUnique.", scope!()), None),
        checked(E::V2017, "5.2", Shall).interpret(concat!("Table 2, SerialNumber. §6.2 says devices need not check this, but it is a requirement on the certificate. That serial numbers are unique per issuer is CertificateNotUnique.", scope!()), None),
    ],
};

/// A validity date of a certificate is not encoded as UTCTime through 2049 and GeneralizedTime from 2050 (§5.2).
pub static CertificateValidityEncoding: Rule<E> = Rule {
    name: "CertificateValidityEncoding",
    category: Category::Security,
    description: "A validity date of a certificate of the signer is not encoded as UTCTime (through 2049) or GeneralizedTime (2050 and later) (§5.2).",
    example: Some("notBefore 2030-01-01 encoded as GeneralizedTime"),
    editions: &[
        checked(E::V2006, "5.2", Shall).interpret(concat!("Table 2, Validity.", scope!()), None),
        checked(E::V2017, "5.2", Shall).interpret(concat!("Table 2, Validity.", scope!()), None),
    ],
};

/// A certificate lacks AuthorityKeyIdentifier, KeyUsage or BasicConstraints (§5.2).
pub static CertificateRequiredExtensionMissing: Rule<E> = Rule {
    name: "CertificateRequiredExtensionMissing",
    category: Category::Security,
    description: "A certificate of the signer lacks the AuthorityKeyIdentifier, KeyUsage or BasicConstraints extension, which all certificates, root certificates included, shall have (§5.2).",
    example: Some("a root certificate without AuthorityKeyIdentifier"),
    editions: &[
        checked(E::V2006, "5.2", Shall).interpret(concat!("Table 2, AuthorityKeyIdentifier, KeyUsage and BasicConstraint rows (§6.2 rule 4).", scope!()), None),
        checked(E::V2017, "5.2", Shall).interpret(concat!("Table 2, AuthorityKeyIdentifier, KeyUsage and BasicConstraint rows (§6.2 rule 4).", scope!()), None),
    ],
};

const UNRECOGNIZED: &str = "Rule 3 rejects a critical extension the device does not recognize; which ones a device recognizes is not in the files.";

/// A certificate has a critical extension that ST 430-2 does not define (§6.2).
pub static CertificateUnknownCriticalExtension: Rule<E> = Rule {
    name: "CertificateUnknownCriticalExtension",
    category: Category::Security,
    description: "A certificate of the signer has an extension marked critical that ST 430-2 does not define, so a conforming device rejects it (§6.2).",
    example: Some("1.3.6.1.4.1.99999.1: critical"),
    editions: &[
        checked(E::V2006, "6.2", Shall).severity(Severity::Warning).reason(UNRECOGNIZED).interpret(concat!("§6.2 rule 3: a certificate with an unrecognized critical extension is rejected. Recognized here are the extensions of Table 1 (AuthorityKeyIdentifier, KeyUsage, BasicConstraints) and SubjectKeyIdentifier, which the AuthorityKeyIdentifier of the next certificate refers to. Which extensions a device recognizes depends on the device: one that knows the extension accepts the certificate, one that does not rejects it, so another critical extension is a warning, not an error.", scope!()), None),
        checked(E::V2017, "6.2", Shall).severity(Severity::Warning).reason(UNRECOGNIZED).interpret(concat!("§6.2 rule 3: a certificate with an unrecognized critical extension is rejected. Recognized here are the extensions of Table 1 (AuthorityKeyIdentifier, KeyUsage, BasicConstraints) and SubjectKeyIdentifier, which the AuthorityKeyIdentifier of the next certificate refers to. Which extensions a device recognizes depends on the device: one that knows the extension accepts the certificate, one that does not rejects it, so another critical extension is a warning, not an error.", scope!()), None),
    ],
};

macro_rules! bc_reading {
    () => {
        "Table 2, BasicConstraint (CA true only for certificate signing certificates, otherwise CA false and PathLenConstraint absent or zero), with §6.2 rule 5 (with CA true a PathLenConstraint of zero or more is present). Whether the leaf or the CA rules apply follows the certificate's own CA attribute (§6.2 rules 5, 6 and 8), not its place in the chain. A certificate that issues another one of the chain signs certificates, so it shall have CA true; and Table 1 gives the PathLenConstraint as the maximum number of certificate signing certificates that can appear in the chain below it, so it shall allow those below it (the first of the chain signs the document and is not counted). That the certificate that signed has CA true is CertificateSigningCertificateIsCa."
    };
}

/// The BasicConstraints of a certificate do not fit its CA attribute or its place in the chain (§5.2).
pub static CertificateBasicConstraints: Rule<E> = Rule {
    name: "CertificateBasicConstraints",
    category: Category::Security,
    description: "The BasicConstraints of a certificate of the signer do not fit it: with CA true a PathLenConstraint shall be present and large enough for the certificate signing certificates below it in the chain; with CA false PathLenConstraint shall be absent or zero, and the certificate shall not sign another certificate of the chain (§5.2).",
    example: Some("an issuer certificate with CA:TRUE and no pathlen"),
    editions: &[
        checked(E::V2006, "5.2", Shall).interpret(concat!(bc_reading!(), scope!()), None),
        checked(E::V2017, "5.2", Shall).interpret(concat!(bc_reading!(), scope!()), None),
    ],
};

/// The KeyUsage of a certificate does not fit its CA attribute (§6.2 rule 6).
pub static CertificateKeyUsage: Rule<E> = Rule {
    name: "CertificateKeyUsage",
    category: Category::Security,
    description: "The KeyUsage of a certificate of the signer does not fit its CA attribute: with CA true keyCertSign is set and no other flag but cRLSign; with CA false neither keyCertSign nor cRLSign is set, and digitalSignature and keyEncipherment are (2006: both; 2017: either or both) (§6.2 rule 6).",
    example: Some("a certificate with CA false has keyCertSign"),
    editions: &[
        checked(E::V2006, "6.2", Shall).interpret(concat!("§6.2 rule 6, chosen by the certificate's own CA attribute (BasicConstraints), with Table 2, KeyUsage. Table 2 says only keyCertSign shall be true for certificate signing certificates while rule 6 also lets cRLSign be set; rule 6 is followed here, and cRLSign on a CA certificate is CertificateCaCrlSign. With CA false both digitalSignature and keyEncipherment shall be set in this edition (Table 2 and rule 6).", scope!()), None),
        checked(E::V2017, "6.2", Shall).interpret(concat!("§6.2 rule 6, chosen by the certificate's own CA attribute (BasicConstraints), with Table 2, KeyUsage. Table 2 says only keyCertSign shall be true for certificate signing certificates while rule 6 also lets cRLSign be set; rule 6 is followed here, and cRLSign on a CA certificate is CertificateCaCrlSign. With CA false digitalSignature or keyEncipherment, or both, shall be set in this edition.", scope!()), None),
    ],
};

const CRL_SIGN: &str = "Table 2 allows only keyCertSign on a certificate signing certificate, but §6.2 rule 6 lets cRLSign be set as well, so a device that follows rule 6 accepts it.";

/// A CA certificate has cRLSign, which Table 2 does not allow (§5.2).
pub static CertificateCaCrlSign: Rule<E> = Rule {
    name: "CertificateCaCrlSign",
    category: Category::Security,
    description: "A CA certificate of the signer has the cRLSign KeyUsage flag besides keyCertSign; Table 2 allows only keyCertSign (§5.2).",
    example: Some("KeyUsage: Certificate Sign, CRL Sign"),
    editions: &[
        checked(E::V2006, "5.2", Shall).severity(Severity::Warning).reason(CRL_SIGN).interpret(concat!("Table 2, KeyUsage: for certificate signing certificates only the KeyCertSign flag shall be true. §6.2 rule 6 lets a validating device accept cRLSign as well (only keyCertSign \"and optionally, the cRLsign, flag\"), so the two texts differ: the certificate breaks Table 2 but is accepted under rule 6, which is why it is a warning.", scope!()), None),
        checked(E::V2017, "5.2", Shall).severity(Severity::Warning).reason(CRL_SIGN).interpret(concat!("Table 2, KeyUsage: for certificate signing certificates only the KeyCertSign flag shall be true. §6.2 rule 6 lets a validating device accept cRLSign as well (only keyCertSign \"and optionally, the cRLsign, flag\"), so the two texts differ: the certificate breaks Table 2 but is accepted under rule 6, which is why it is a warning.", scope!()), None),
    ],
};

/// The certificate that signed is a CA certificate, not a leaf certificate (Annex B).
pub static CertificateSigningCertificateIsCa: Rule<E> = Rule {
    name: "CertificateSigningCertificateIsCa",
    category: Category::Security,
    description: "The certificate that signed the document is a CA certificate (BasicConstraints CA true), not a leaf certificate (Annex B).",
    example: Some("the document is signed with the root certificate's key"),
    editions: &[
        checked(E::V2006, "B", May).interpret(concat!("Informative Annex B: the leaf certificate is the end of the chain furthest from the root, and the non-leaf certificates are CA certificates; §6.2 rule 8 calls a certificate with CA false a leaf certificate. The certificate that signed is the end of the signer's chain, so it is expected to be a leaf. No normative text requires it, so this is information; the certificate itself is checked against the CA rules its CA attribute selects.", scope!()), None),
        checked(E::V2017, "B", May).interpret(concat!("Informative Annex B: the leaf certificate is the end of the chain furthest from the root, and the non-leaf certificates are CA certificates; §6.2 rule 8 calls a certificate with CA false a leaf certificate. The certificate that signed is the end of the signer's chain, so it is expected to be a leaf. No normative text requires it, so this is information; the certificate itself is checked against the CA rules its CA attribute selects.", scope!()), None),
    ],
};

/// The subject or issuer name of a certificate does not have exactly one dnQualifier, OrganizationName, OrganizationUnitName and CommonName as PrintableString, or has a CountryName (§5.3).
pub static CertificateNameAttributes: Rule<E> = Rule {
    name: "CertificateNameAttributes",
    category: Category::Security,
    description: "The subject or issuer name of a certificate of the signer does not hold exactly one dnQualifier, OrganizationName, OrganizationUnitName and CommonName, each a PrintableString, or holds a CountryName (§5.3).",
    example: Some("subject C=NL, O=…, CN=… (a CountryName, no OrganizationUnitName)"),
    editions: &[
        checked(E::V2006, "5.3", Shall).interpret(concat!("Table 3 (no CountryName) and §5.3.1 to §5.3.4 (one instance each, PrintableString; the dnQualifier is a base64 PrintableString).", scope!()), None),
        checked(E::V2017, "5.3", Shall).interpret(concat!("Table 3 (no CountryName) and §5.3.1 to §5.3.4 (one instance each, PrintableString; the dnQualifier is a base64 PrintableString).", scope!()), None),
    ],
};

/// The OrganizationName of a certificate's issuer and subject names differ (§5.3.2).
pub static CertificateOrganizationNameMismatch: Rule<E> = Rule {
    name: "CertificateOrganizationNameMismatch",
    category: Category::Security,
    description: "The OrganizationName in the issuer name of a certificate of the signer is not the one in its subject name: all certificates that chain back to one root have the same OrganizationName (§5.3.2).",
    example: Some("subject O=someone else, issuer O=imferno test"),
    editions: &[
        checked(E::V2006, "5.3.2", Shall).interpret(concat!("§5.3.2 and §6.2 rule 7. That the OrganizationName is unique among vendors cannot be checked.", scope!()), None),
        checked(E::V2017, "5.3.2", Shall).interpret(concat!("§5.3.2 and §6.2 rule 7. That the OrganizationName is unique among vendors cannot be checked.", scope!()), None),
    ],
};

/// The CommonName of a certificate does not start with its roles and a period (§5.3.4).
pub static CertificateCommonNameRoles: Rule<E> = Rule {
    name: "CertificateCommonNameRoles",
    category: Category::Security,
    description: "The CommonName of a certificate of the signer is not a list of roles (words of letters separated by single spaces) and a period followed by a label, or a leaf certificate (CA false) names no role (§5.3.4).",
    example: Some("CN=signer.example (no role before the first period)"),
    editions: &[
        checked(E::V2006, "5.3.4", Shall).interpret(concat!("§5.3.4 and §6.2 rule 8: the part before the leftmost period lists the roles; a leaf certificate (CA false) names at least one, a certificate with CA true may name none, in which case the CommonName starts with the period. Which roles are expected is application context and not checked.", scope!()), None),
        checked(E::V2017, "5.3.4", Shall).interpret(concat!("§5.3.4 and §6.2 rule 8: the part before the leftmost period lists the roles; a leaf certificate (CA false) names at least one, a certificate with CA true may name none, in which case the CommonName starts with the period. Which roles are expected is application context and not checked.", scope!()), None),
    ],
};

/// The dnQualifier of a certificate's subject or issuer name is not the thumbprint of the subject's or issuer's public key (§5.3.1).
pub static CertificateDnQualifier: Rule<E> = Rule {
    name: "CertificateDnQualifier",
    category: Category::Security,
    description: "The dnQualifier of the subject name of a certificate of the signer is not the base64 SHA-1 thumbprint of its public key, or the dnQualifier of its issuer name is not the thumbprint of the key in the issuer's certificate (§5.3.1).",
    example: Some("dnQualifier=dGVzdCBzaWduZXIgZG5xdWFsaQ= but the key's thumbprint is jMZVX…"),
    editions: &[
        checked(E::V2006, "5.3.1", Shall).interpret(concat!("§5.3.1 with the thumbprint of §5.4 (SHA-1 of the subjectPublicKey BIT STRING contents, base64); §6.2 rules 13 and 17. The issuer's dnQualifier is checked when KeyInfo holds the issuer's certificate.", scope!()), None),
        checked(E::V2017, "5.3.1", Shall).interpret(concat!("§5.3.1 with the thumbprint of §5.4 (SHA-1 of the subjectPublicKey BIT STRING contents, base64); §6.2 rules 13 and 17. The issuer's dnQualifier is checked when KeyInfo holds the issuer's certificate.", scope!()), None),
    ],
};

/// The AuthorityKeyIdentifier of a certificate does not identify the certificate of its issuer (§6.2).
pub static CertificateAuthorityKeyIdentifier: Rule<E> = Rule {
    name: "CertificateAuthorityKeyIdentifier",
    category: Category::Security,
    description: "The AuthorityKeyIdentifier of a certificate of the signer does not identify the certificate of its issuer in KeyInfo, so a device that looks up the issuer by it does not find it (§6.2).",
    example: Some("AuthorityKeyIdentifier keyid CA:87:… but the issuer's key identifier is 3F:12:…"),
    editions: &[
        checked(E::V2006, "6.2", Shall).interpret(concat!("§6.2 rule 14. The issuer is the certificate whose key verifies the certificate's signature; its AuthorityKeyIdentifier shall name it by keyIdentifier (the issuer's SubjectKeyIdentifier, or the SHA-1 of its key) or by authorityCertSerialNumber (Table 2), the serial number of the issuer's certificate. Checked when KeyInfo holds the issuer's certificate.", scope!()), None),
        checked(E::V2017, "6.2", Shall).interpret(concat!("§6.2 rule 14. The issuer is the certificate whose key verifies the certificate's signature; its AuthorityKeyIdentifier shall name it by keyIdentifier (the issuer's SubjectKeyIdentifier, or the SHA-1 of its key) or by authorityCertSerialNumber (Table 2), the serial number of the issuer's certificate. Checked when KeyInfo holds the issuer's certificate.", scope!()), None),
    ],
};

/// The validity period of a certificate is not within that of its issuer's certificate (§6.2).
pub static CertificateValidityNotNested: Rule<E> = Rule {
    name: "CertificateValidityNotNested",
    category: Category::Security,
    description: "The validity period of a certificate of the signer is not within the validity period of its issuer's certificate (§6.2).",
    example: Some("the signer's certificate is valid until 2130, its issuer's until 2125"),
    editions: &[
        checked(E::V2006, "6.2", Shall).interpret(concat!("§6.2 rule 18: the start date of the child shall be the same as or later than the parent's, the end date the same as or earlier. Whether a certificate is valid at a given time (rule 9) needs a time the files do not give and is not checked.", scope!()), None),
        checked(E::V2017, "6.2", Shall).interpret(concat!("§6.2 rule 18: the start date of the child shall be the same as or later than the parent's, the end date the same as or earlier. Whether a certificate is valid at a given time (rule 9) needs a time the files do not give and is not checked.", scope!()), None),
    ],
};

const NOT_SHALL: &str = "Table 2 calls the serial number a unique number assigned by the issuer and the subject name globally unique, without a \"shall\"; two different certificates that share them are a fault of the issuing system, reported as a warning.";

/// Two different certificates of the package's signatures share an issuer and serial number, or a subject name with different keys (§5.2).
pub static CertificateNotUnique: Rule<E> = Rule {
    name: "CertificateNotUnique",
    category: Category::Security,
    description: "Two different certificates in the signatures of the package have the same issuer name and serial number, or the same subject name with different public keys (§5.2).",
    example: Some("two certificates, both serial number 4097 of issuer CN=.root…, with different contents"),
    editions: &[
        checked(E::V2006, "5.2", May).severity(Severity::Warning).reason(NOT_SHALL).interpret(concat!("Table 2: SerialNumber \"Unique number assigned by Issuer\", Subject \"Globally unique name of the entity that controls access to the private key\" (Table 1: the serial number is uniquely chosen by the issuer). Checked among the certificates of the KeyInfo of every signed Packing List and CPL of the package (and, under ST 2067-2:2020, Sidecar Composition Map): two certificates with different contents and the same issuer name and serial number, or the same subject name and different public keys (key thumbprints). The same certificate in several documents is one. Uniqueness can't be checked beyond this package.", scope!()), None),
        checked(E::V2017, "5.2", May).severity(Severity::Warning).reason(NOT_SHALL).interpret(concat!("Table 2: SerialNumber \"Unique number assigned by Issuer\", Subject \"Globally unique name of the entity that controls access to the private key\" (Table 1: the serial number is uniquely chosen by the issuer). Checked among the certificates of the KeyInfo of every signed Packing List and CPL of the package (and, under ST 2067-2:2020, Sidecar Composition Map): two certificates with different contents and the same issuer name and serial number, or the same subject name and different public keys (key thumbprints). The same certificate in several documents is one. Uniqueness can't be checked beyond this package.", scope!()), None),
    ],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &CertificateNotVersion3,
    &CertificateSignatureAlgorithm,
    &CertificatePublicKey,
    &CertificateSerialNumber,
    &CertificateValidityEncoding,
    &CertificateRequiredExtensionMissing,
    &CertificateUnknownCriticalExtension,
    &CertificateBasicConstraints,
    &CertificateKeyUsage,
    &CertificateCaCrlSign,
    &CertificateSigningCertificateIsCa,
    &CertificateNameAttributes,
    &CertificateOrganizationNameMismatch,
    &CertificateCommonNameRoles,
    &CertificateDnQualifier,
    &CertificateAuthorityKeyIdentifier,
    &CertificateValidityNotNested,
    &CertificateNotUnique,
];
