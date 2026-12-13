//! Rule table: SMPTE ST 2067-9 (Sidecar Composition Map).
//!
//! Every row checked against the text of its edition (C1/C4).

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::Shall;
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2067-9 (Sidecar Composition Map) imferno knows.
    pub enum St2067_9Edition for Spec::St2067_9 {
        V2018 => "2018",
    }
}

type E = St2067_9Edition;

/// SidecarCompositionMap document is not well-formed XML (§6.1).
pub static MalformedXml: Rule<E> = Rule {
    name: "MalformedXml",
    category: Category::Reference,
    description: "SidecarCompositionMap document is not well-formed XML (§6.1).",
    example: Some("SCM_<uuid>.xml ends mid-element or has mismatched tags."),
    editions: &[checked(E::V2018, "6.1", Shall)
        .severity(Severity::Critical)
        .reason("A Sidecar Composition Map that is not XML cannot be processed further.")],
};

/// A sidecar asset shall not be referenced by any Virtual Track of its associated Compositions (§5).
pub static SidecarAssetReferencedByVirtualTrack: Rule<E> = Rule {
    name: "SidecarAssetReferencedByVirtualTrack",
    category: Category::Reference,
    description: "A sidecar asset shall not be referenced by any Virtual Track of its associated Compositions (§5).",
    example: Some(
        "A CPL listed in the sidecar asset's AssociatedCPLList has a <Resource><TrackFileId> that points at the sidecar asset.",
    ),
    editions: &[checked(E::V2018, "5", Shall)],
};

/// Duplicate SidecarAsset Id within SidecarAssetList (§7.2.3).
pub static DuplicateAssetId: Rule<E> = Rule {
    name: "DuplicateAssetId",
    category: Category::Reference,
    description: "Duplicate SidecarAsset Id within SidecarAssetList (§7.2.3).",
    example: Some("Two <SidecarAsset> entries in one SCM share the same <Id>urn:uuid:abc…</Id>."),
    editions: &[checked(E::V2018, "7.2.3", Shall)],
};

/// Signer element is present but the required Signature element is absent (§7.2.4).
pub static SignerWithoutSignature: Rule<E> = Rule {
    name: "SignerWithoutSignature",
    category: Category::Reference,
    description: "Signer element is present but the required Signature element is absent (§7.2.4).",
    example: Some("<Signer>…</Signer> appears but no sibling <Signature> follows."),
    editions: &[checked(E::V2018, "7.2.4", Shall)],
};

/// Signature element is present but the required Signer element is absent (§7.2.5).
pub static SignatureWithoutSigner: Rule<E> = Rule {
    name: "SignatureWithoutSigner",
    category: Category::Reference,
    description: "Signature element is present but the required Signer element is absent (§7.2.5).",
    example: Some("<Signature>…</Signature> appears without a preceding <Signer>."),
    editions: &[checked(E::V2018, "7.2.5", Shall)],
};

/// SidecarAsset Id is not an asset of the Packing List of the IMP that carries the SCM (§8).
pub static SidecarAssetNotFound: Rule<E> = Rule {
    name: "SidecarAssetNotFound",
    category: Category::Reference,
    description: "SidecarAsset Id is not an asset of the Packing List of the IMP that carries the SCM (§8).",
    example: Some("<SidecarAsset><Id>urn:uuid:abc…</Id> references a UUID that the Packing List listing the SCM does not list."),
    editions: &[
        checked(E::V2018, "8", Shall).interpret("8: an SCM shall only reference Sidecar Assets contained in the same IMP, and 7.3.1: the SidecarAsset Id is the Id the Packing List uses for the asset. The IMP is the Packing List that lists the SCM. An asset the Packing List lists but the Asset Map lacks is ST 2067-2 8.3 UnresolvedUuid (should), not this rule.", None),
    ],
};

/// CPLId in AssociatedCPLList does not reference a known CPL in this package (§7.3.1.1).
pub static CplNotFound: Rule<E> = Rule {
    name: "CplNotFound",
    category: Category::Reference,
    description: "CPLId in AssociatedCPLList does not reference a known CPL in this package (§7.3.1.1).",
    example: Some("<AssociatedCPLList><CPLId>urn:uuid:xyz…</CPLId> points at a CPL that isn't in the package."),
    editions: &[
        checked(E::V2018, "7.3.1.1", Shall).severity(Severity::Warning).reason("§7.3.1.1 requires the CPLId to be the Id of an associated Composition, not of one delivered in the same package; a CPL absent from this package may live in another."),
    ],
};

/// Duplicate CPLId within a single AssociatedCPLList (§7.3.1.1).
pub static DuplicateCplId: Rule<E> = Rule {
    name: "DuplicateCplId",
    category: Category::Reference,
    description: "Duplicate CPLId within a single AssociatedCPLList (§7.3.1.1).",
    example: Some("An <AssociatedCPLList> contains the same <CPLId>urn:uuid:xyz…</CPLId> twice."),
    editions: &[checked(E::V2018, "7.3.1.1", Shall)],
};

/// The digest of the Sidecar Composition Map, without its Signature, differs from the DigestValue of the Signature: the SCM was changed after it was signed, so the signature does not apply to the entire SCM (§7.2.5).
pub static SignatureDigestMismatch: Rule<E> = Rule {
    name: "SignatureDigestMismatch",
    category: Category::Security,
    description: "The digest of the Sidecar Composition Map, without its Signature, differs from the DigestValue of the Signature: the SCM was changed after it was signed, so the signature does not apply to the entire SCM (§7.2.5).",
    example: Some("<Annotation> edited after signing: DigestValue 545I… but the document digests to 8Kd2…"),
    editions: &[
        checked(E::V2018, "7.2.5", Shall).interpret("The signature is verified as W3C XML Signature core validation specifies: Canonical XML 1.0 of the document without its Signature (the enveloped-signature transform) digested with the DigestMethod, and the SignatureValue checked with the RSA key of the signer's certificate in KeyInfo. Digests SHA-1 and SHA-256 and signature methods RSA-SHA256 and RSA-SHA1 are verified; a signature with another algorithm, or one whose certificates cannot be read, is not verified (imferno/SignatureNotValidated).", None),
    ],
};

/// The SignatureValue of the Sidecar Composition Map does not verify with the key of the signer's certificate (§7.2.5).
pub static SignatureValueInvalid: Rule<E> = Rule {
    name: "SignatureValueInvalid",
    category: Category::Security,
    description: "The SignatureValue of the Sidecar Composition Map does not verify with the key of the signer's certificate (§7.2.5).",
    example: Some("SignatureValue made with another key than the one of the certificate in KeyInfo"),
    editions: &[
        checked(E::V2018, "7.2.5", Shall).interpret("The signature is verified as W3C XML Signature core validation specifies: Canonical XML 1.0 of the document without its Signature (the enveloped-signature transform) digested with the DigestMethod, and the SignatureValue checked with the RSA key of the signer's certificate in KeyInfo. Digests SHA-1 and SHA-256 and signature methods RSA-SHA256 and RSA-SHA1 are verified; a signature with another algorithm, or one whose certificates cannot be read, is not verified (imferno/SignatureNotValidated). How §7.2.5 is read here: its only \"shall\" on the signature is that it be enveloped and apply to the entire Sidecar Composition Map, and the Signature element is to contain a signature authenticating the SCM. A SignatureValue that does not verify with the signer's key authenticates nothing, so it does not apply to the SCM at all; that is reported under this \"shall\".", None),
    ],
};

/// The Signer of the Sidecar Composition Map does not identify the certificate used to sign it: its X509IssuerSerial names no certificate of KeyInfo, or one whose key does not verify the signature (§7.2.4).
pub static SignerNotSigningCertificate: Rule<E> = Rule {
    name: "SignerNotSigningCertificate",
    category: Category::Security,
    description: "The Signer of the Sidecar Composition Map does not identify the certificate used to sign it: its X509IssuerSerial names no certificate of KeyInfo, or one whose key does not verify the signature (§7.2.4).",
    example: Some("<Signer> names the root certificate; the signer's certificate made the signature"),
    editions: &[
        checked(E::V2018, "7.2.4", Shall).interpret("The Signer's X509IssuerSerial shall name a certificate of KeyInfo, and that certificate's key shall verify the SignatureValue.", None),
    ],
};

/// With X.509 certificates, the Signer of the Sidecar Composition Map does
/// not hold one X509Data with one X509IssuerSerial (§7.2.4).
pub static SignerX509Data: Rule<E> = Rule {
    name: "SignerX509Data",
    category: Category::Structure,
    description: "X.509 certificates are used, but the Signer of the Sidecar Composition Map does not hold exactly one X509Data element with exactly one X509IssuerSerial element (§7.2.4).",
    example: Some("<Signer><ds:X509Data>…</ds:X509Data><ds:X509Data>…</ds:X509Data></Signer>"),
    editions: &[
        checked(E::V2018, "7.2.4", Shall).interpret("X.509 certificates are taken to be used when the Signer or the KeyInfo of the Signature holds an X509Data element.", None),
    ],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &SignatureDigestMismatch,
    &SignatureValueInvalid,
    &SignerNotSigningCertificate,
    &SignerX509Data,
    &MalformedXml,
    &SidecarAssetReferencedByVirtualTrack,
    &DuplicateAssetId,
    &SignerWithoutSignature,
    &SignatureWithoutSigner,
    &SidecarAssetNotFound,
    &CplNotFound,
    &DuplicateCplId,
];
