//! Requirements of SMPTE ST 430-2 (Digital Certificate), editions 2006 and
//! 2017 (clause per edition, in that order).
//!
//! ST 2067-2:2013 and :2016 cite the 2006 edition, ST 2067-2:2020 the 2017
//! edition, for the certificate that signs a CPL (2020: and a Sidecar
//! Composition Map) and every certificate of the chain of a Packing List
//! signer. imferno checks the certificates in the KeyInfo of those
//! signatures. The 2017 edition lets a leaf certificate set either
//! digitalSignature or keyEncipherment (2006: both), and asks CA false of
//! every certificate that does not sign certificates (2006: of security
//! devices in theatres).

use super::ReqStrength::{Shall, ShallNot, Should};
use super::{c, na, nc, nm, nm_part, sum, Entry, Uncounted};
use super::{FREE_TEXT, READERS};

/// A certificate that does not read as DER.
const NOT_DER: &str = "a certificate that does not read as a DER X.509 certificate is reported only as a signature that could not be verified, not as a breach of this profile";
/// What needs the issuer's certificate.
const ISSUER: &str =
    "checked when KeyInfo holds the certificate of the issuer; without it the files cannot show it";

pub(crate) static ENTRIES: &[Entry] = &[
    // 5 Certificate Fields
    sum(&["5", "5"], Shall, "Certificates use the X.509 version 3 format as constrained by this clause", &["5.1", "5.2", "5.3", "5.4"]),
    nc(&["5.1", "5.1"], Shall, "Certificates are DER encoded", NOT_DER),
    nc(&["5.1", "5.1"], Shall, "SignatureAlgorithm and SignatureValue sit outside the signed part", NOT_DER),
    c(&["5.1", "5.1"], Shall, "The fields after SubjectPublicKeyInfo are extensions of the signed part", &["CertificateRequiredExtensionMissing"]),
    na(&["5.1", "5.1"], Shall, "Implementations ignore extensions they do not understand", READERS),
    c(&["5.2", "5.2"], Shall, "SignatureAlgorithm is sha256WithRSAEncryption", &["CertificateSignatureAlgorithm"]),
    nm_part(&["5.2", "5.2"], Shall, "SignatureValue holds a SHA-256 with RSA signature", "the signature is verified with the issuer's key when KeyInfo holds the issuer's certificate (a failure is reported as an incomplete chain); without that certificate the files cannot show it", &["ST2067-2/SignatureChainIncomplete", "ST429-8/SignatureChainIncomplete"]),
    c(&["5.2", "5.2"], Shall, "Version is X.509 version 3", &["CertificateNotVersion3"]),
    c(&["5.2", "5.2"], Shall, "SerialNumber is an unsigned integer of at most 64 bits", &["CertificateSerialNumber"]),
    c(&["5.2", "5.2"], Shall, "The Signature field inside the signed part is sha256WithRSAEncryption", &["CertificateSignatureAlgorithm"]),
    c(&["5.2", "5.2"], Shall, "Validity dates up to 2049 are UTCTime, from 2050 GeneralizedTime", &["CertificateValidityEncoding"]),
    c(&["5.2", "5.2"], Shall, "The subject public key is an RSA key", &["CertificatePublicKey"]),
    c(&["5.2", "5.2"], Shall, "The RSA modulus is 2048 bits", &["CertificatePublicKey"]),
    c(&["5.2", "5.2"], Shall, "The public exponent is 65537", &["CertificatePublicKey"]),
    nm(&["5.2", "5.2"], Should, "Certificates that share a public key belong to the same entity or device", "which entity or device a certificate stands for is not something software can tell from the files"),
    c(&["5.2", "5.2"], Shall, "Every certificate, a root too, has an AuthorityKeyIdentifier", &["CertificateRequiredExtensionMissing"]),
    c(&["5.2", "5.2"], Shall, "Every certificate, a root too, has a KeyUsage", &["CertificateRequiredExtensionMissing"]),
    c(&["5.2", "5.2"], Shall, "A certificate signing certificate sets only the keyCertSign flag", &["CertificateKeyUsage", "CertificateCaCrlSign"]),
    c(&["5.2", ""], Shall, "A leaf certificate sets both digitalSignature and keyEncipherment", &["CertificateKeyUsage"]),
    c(&["", "5.2"], Shall, "A leaf certificate sets digitalSignature, keyEncipherment or both", &["CertificateKeyUsage"]),
    c(&["5.2", "5.2"], Shall, "Every certificate has BasicConstraints", &["CertificateRequiredExtensionMissing"]),
    nm_part(&["5.2", "5.2"], Shall, "Only certificate signing certificates have CA true", "a certificate with CA true whose KeyUsage lacks keyCertSign is reported; whether one with CA true signs certificates is not in the files when it signs none in KeyInfo (one that signed the document is reported only as information, CertificateSigningCertificateIsCa)", &["CertificateKeyUsage"]),
    nm_part(&["5.2", ""], Shall, "Certificates of security devices in theatres have CA false and no PathLenConstraint other than zero", "a certificate with CA false is checked to have no PathLenConstraint other than zero; whether a certificate is that of a security device in a theatre is not in the files", &["CertificateBasicConstraints"]),
    nm_part(&["", "5.2"], Shall, "Other certificates have CA false and no PathLenConstraint other than zero", "a certificate with CA false is checked to have no PathLenConstraint other than zero, and one with CA true is reported when its KeyUsage lacks keyCertSign; whether a certificate with CA true signs certificates is not in the files when it signs none in KeyInfo", &["CertificateBasicConstraints", "CertificateKeyUsage"]),
    // 5.3 Naming and Roles
    c(&["5.3", "5.3"], ShallNot, "Names hold no CountryName", &["CertificateNameAttributes"]),
    c(&["5.3.1", "5.3.1"], Shall, "Subject and issuer names each hold exactly one dnQualifier", &["CertificateNameAttributes"]),
    c(&["5.3.2", "5.3.2"], Shall, "OrganizationName is a PrintableString", &["CertificateNameAttributes"]),
    nm(&["5.3.2", "5.3.2"], Should, "OrganizationName is a name people understand, of the organization that holds the root of trust", FREE_TEXT),
    c(&["5.3.2", "5.3.2"], Shall, "The issuer's OrganizationName equals the subject's", &["CertificateOrganizationNameMismatch"]),
    nm_part(&["5.3.2", "5.3.2"], Shall, "All certificates that chain back to one root have the same OrganizationName", "compared between the subject and issuer names of each certificate checked, which carries it along the chain in KeyInfo; other chains to the same root are not delivered", &["CertificateOrganizationNameMismatch"]),
    nm(&["5.3.2", "5.3.2"], Shall, "OrganizationName is unique to its vendor", "the names other vendors use are not in the files"),
    nm(&["5.3.2", "5.3.2"], Should, "OrganizationName values differ enough that people do not confuse them", "the names other vendors use are not in the files, and whether people confuse two names is not something software can tell"),
    c(&["5.3.3", "5.3.3"], Shall, "Subject and issuer names each hold one OrganizationUnitName", &["CertificateNameAttributes"]),
    c(&["5.3.3", "5.3.3"], Shall, "OrganizationUnitName is a PrintableString", &["CertificateNameAttributes"]),
    c(&["5.3.4", "5.3.4"], Shall, "Subject and issuer names each hold exactly one CommonName", &["CertificateNameAttributes"]),
    c(&["5.3.4", "5.3.4"], Shall, "CommonName is a PrintableString", &["CertificateNameAttributes"]),
    c(&["5.3.4", "5.3.4"], Shall, "The CommonName of a leaf certificate names a role", &["CertificateCommonNameRoles"]),
    c(&["5.3.4", "5.3.4"], Shall, "A CommonName without roles starts with a period", &["CertificateCommonNameRoles"]),
    // 5.4 Certificate and Public Key Thumbprint
    nm_part(&["5.4", "5.4"], Shall, "The public key thumbprint is the SHA-1 of the contents of the subjectPublicKey bit string", "checked as the dnQualifier of each subject name, and of each issuer name when KeyInfo holds the issuer's certificate; without that certificate the files cannot show the issuer's key", &["CertificateDnQualifier"]),
    // 6 Certificate Processing Rules
    na(&["6.1", "6.1"], Shall, "The validation context always holds the chain being validated", READERS),
    na(&["6.2", "6.2"], Shall, "A device validating a chain takes at least the listed steps", READERS),
    c(&["6.2", ""], Shall, "Rule 6: CA certificates set keyCertSign and at most cRLSign; others set neither, and both digitalSignature and keyEncipherment", &["CertificateKeyUsage"]),
    c(&["", "6.2"], Shall, "Rule 6: CA certificates set keyCertSign and at most cRLSign; others set neither, and digitalSignature, keyEncipherment or both", &["CertificateKeyUsage"]),
    c(&["6.2", "6.2"], Shall, "Rule 8: a CA certificate that names no role starts its CommonName with a period", &["CertificateCommonNameRoles"]),
    na(&["", "6.2"], Should, "Rule 8: devices ignore roles they do not recognize", READERS),
    nm_part(&["6.2", "6.2"], Shall, "Rule 18: a certificate is valid within the validity period of its issuer's certificate", ISSUER, &["CertificateValidityNotNested"]),
];

pub(crate) static UNCOUNTED: &[Uncounted] = &[
    Uncounted {
        rule: "CertificateUnknownCriticalExtension",
        why: "§6.2 rule 3 is a step of the validating device (reject a certificate with an unrecognized critical extension), with no shall on the certificate; the rule is a warning",
    },
    Uncounted {
        rule: "CertificateAuthorityKeyIdentifier",
        why: "§6.2 rule 14 is a step of the validating device (look the issuer up by the AuthorityKeyIdentifier), and Table 2 says what the identifier names without a shall",
    },
    Uncounted {
        rule: "CertificateSigningCertificateIsCa",
        why: "rests on the informative Annex B (the leaf is the end of the chain); information only",
    },
    Uncounted {
        rule: "CertificateNotUnique",
        why: "Tables 1 and 2 call the serial number and subject name unique without a shall; the rule is a warning",
    },
];
