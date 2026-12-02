//! Rule table: SMPTE ST 429-8 (Packing List).
//!
//! The Packing List of an ST 2067-2:2013 IMP (2013 §7.1). Later IMF
//! editions report the Size and Hash checks under ST 2067-2 (ingest, §8.3);
//! their Packing List is still an ST 429-8 document (2016 Annex K, 2020
//! Annex J), so MalformedXml applies to every edition.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::{Shall, Should};
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::Category;

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 429-8 (Packing List) imferno knows.
    pub enum St429_8Edition for Spec::St429_8 {
        V2007 => "2007",
    }
}

type E = St429_8Edition;

/// The asset's size differs from the Size the Packing List declares.
pub static SizeMismatch: Rule<E> = Rule {
    name: "SizeMismatch",
    category: Category::Asset,
    description: "The asset's size differs from the Size element the Packing List declares for it.",
    example: Some("<Size>1048576</Size> but the file is 1048000 bytes"),
    editions: &[
        checked(E::V2007, "6.4", Shall).interpret("§6.4 defines Size declaratively (it \"contains the size of the asset\"); a Size that differs from the asset's size makes the element wrong, so imferno treats it as a requirement.", None),
    ],
};

/// The asset's SHA-1 digest differs from the Hash the Packing List declares.
pub static ChecksumMismatch: Rule<E> = Rule {
    name: "ChecksumMismatch",
    category: Category::Asset,
    description: "The asset's SHA-1 message digest differs from the Hash element the Packing List declares for it.",
    example: Some("<Hash>2jmj7l5rSw0yVb/vlWAYkK/YBwk=</Hash> but the file's SHA-1 differs"),
    editions: &[
        checked(E::V2007, "6.3", Shall),
    ],
};

/// The Packing List document is not well-formed XML.
pub static MalformedXml: Rule<E> = Rule {
    name: "MalformedXml",
    category: Category::Structure,
    description: "The Packing List document is not a well-formed XML 1.0 document (§5).",
    example: Some("Text after `</PackingList>`, or an attribute repeated on one element"),
    editions: &[checked(E::V2007, "5", Shall)],
};

/// The Packing List has a Signer but no Signature.
pub static SignerWithoutSignature: Rule<E> = Rule {
    name: "SignerWithoutSignature",
    category: Category::Reference,
    description: "The Packing List has a Signer element but no Signature element (§5.9).",
    example: Some("<Signer>…</Signer> as a child of <PackingList>, with no <ds:Signature>"),
    editions: &[checked(E::V2007, "5.9", Shall)],
};

/// The Packing List has a Signature but no Signer.
pub static SignatureWithoutSigner: Rule<E> = Rule {
    name: "SignatureWithoutSigner",
    category: Category::Reference,
    description: "The Packing List has a Signature element but no Signer element (§5.10).",
    example: Some("<ds:Signature>…</ds:Signature> as a child of <PackingList>, with no <Signer>"),
    editions: &[checked(E::V2007, "5.10", Shall)],
};

/// With X.509 certificates, the Signer does not hold one X509Data with one
/// X509IssuerSerial.
pub static SignerX509Data: Rule<E> = Rule {
    name: "SignerX509Data",
    category: Category::Structure,
    description: "X.509 certificates are used, but the Signer of the Packing List does not hold exactly one X509Data element with exactly one X509IssuerSerial element (§5.9).",
    example: Some("<Signer><ds:X509Data>…</ds:X509Data><ds:X509Data>…</ds:X509Data></Signer>"),
    editions: &[checked(E::V2007, "5.9", Shall).interpret(X509_USED, None)],
};

const X509_USED: &str = "X.509 certificates are taken to be used when the Signer or the KeyInfo of the Signature holds an X509Data element.";

/// The Signature has no KeyInfo.
pub static SignatureKeyInfoMissing: Rule<E> = Rule {
    name: "SignatureKeyInfoMissing",
    category: Category::Structure,
    description: "The Signature of the Packing List has no KeyInfo element (§5.10).",
    example: Some("<ds:Signature><ds:SignedInfo>…</ds:SignedInfo><ds:SignatureValue>…</ds:SignatureValue></ds:Signature>"),
    editions: &[checked(E::V2007, "5.10", Shall).interpret("Only the presence of KeyInfo is checked; whether it holds the entire certificate chain needs the certificates to be read, which is part of signature verification.", None)],
};

/// The Signature has an Object element, or a Reference URI that is not "".
pub static SignatureNotEnveloped: Rule<E> = Rule {
    name: "SignatureNotEnveloped",
    category: Category::Structure,
    description: "The Signature of the Packing List has an Object element, or a Reference whose URI attribute is not the empty string (§5.10).",
    example: Some("<ds:Reference URI=\"#pkl\">…</ds:Reference>"),
    editions: &[checked(E::V2007, "5.10", Shall).interpret("A Reference without a URI attribute does not have it set to the empty string and is reported.", None)],
};

/// A Reference does not have a single SHA-1 DigestMethod.
pub static SignatureDigestMethod: Rule<E> = Rule {
    name: "SignatureDigestMethod",
    category: Category::Structure,
    description: "A Reference of the Packing List Signature does not hold exactly one DigestMethod element with the SHA-1 algorithm (http://www.w3.org/2000/09/xmldsig#sha1) (§5.10).",
    example: Some("<ds:DigestMethod Algorithm=\"http://www.w3.org/2001/04/xmlenc#sha256\"/>"),
    editions: &[checked(E::V2007, "5.10", Shall)],
};

/// A Reference does not have a single enveloped-signature Transform.
pub static SignatureTransform: Rule<E> = Rule {
    name: "SignatureTransform",
    category: Category::Structure,
    description: "A Reference of the Packing List Signature does not hold exactly one Transform element with the enveloped-signature algorithm (http://www.w3.org/2000/09/xmldsig#enveloped-signature) (§5.10).",
    example: Some("<ds:Reference URI=\"\"><ds:DigestMethod …/>…</ds:Reference>  <!-- no Transform -->"),
    editions: &[checked(E::V2007, "5.10", Shall)],
};

/// The CanonicalizationMethod is not XML C14N 2001-03-15.
pub static SignatureCanonicalizationMethod: Rule<E> = Rule {
    name: "SignatureCanonicalizationMethod",
    category: Category::Structure,
    description: "The CanonicalizationMethod of the Packing List Signature is not http://www.w3.org/TR/2001/REC-xml-c14n-20010315 (§5.10).",
    example: Some("<ds:CanonicalizationMethod Algorithm=\"http://www.w3.org/2001/10/xml-exc-c14n#\"/>"),
    editions: &[checked(E::V2007, "5.10", Shall)],
};

/// The SignatureMethod is not RSA-SHA256.
pub static SignatureMethod: Rule<E> = Rule {
    name: "SignatureMethod",
    category: Category::Structure,
    description: "The SignatureMethod of the Packing List Signature is not http://www.w3.org/2001/04/xmldsig-more#rsa-sha256 (§5.10).",
    example: Some("<ds:SignatureMethod Algorithm=\"http://www.w3.org/2000/09/xmldsig#rsa-sha1\"/>"),
    editions: &[checked(E::V2007, "5.10", Shall)],
};

/// With X.509 certificates, the KeyInfo does not carry X509Data elements
/// of one X509IssuerSerial and one X509Certificate each.
pub static SignatureX509Data: Rule<E> = Rule {
    name: "SignatureX509Data",
    category: Category::Structure,
    description: "X.509 certificates are used, but the KeyInfo of the Packing List Signature holds no X509Data element, or an X509Data element without exactly one X509IssuerSerial and one X509Certificate (§5.10).",
    example: Some("<ds:KeyInfo><ds:X509Data><ds:X509Certificate>…</ds:X509Certificate></ds:X509Data></ds:KeyInfo>  <!-- no X509IssuerSerial -->"),
    editions: &[checked(E::V2007, "5.10", Shall).interpret("X.509 certificates are taken to be used when the Signer or the KeyInfo of the Signature holds an X509Data element. Whether the X509Data elements carry the entire chain needs the certificates to be read, which is part of signature verification.", None)],
};

/// The Type of an asset is not a MIME type.
pub static TypeNotMime: Rule<E> = Rule {
    name: "TypeNotMime",
    category: Category::Metadata,
    description: "The Type of a Packing List asset is not a MIME type string (type/subtype with optional parameters, RFC 2045) (§6.5).",
    example: Some("<Type>MXF video</Type>"),
    editions: &[checked(E::V2007, "6.5", Shall).interpret("Checks the RFC 2045 syntax: a type and a subtype token separated by '/', followed by ';'-separated attribute=value parameters (a value is a token or a quoted string). Whether the type is registered is not checked.", None)],
};

/// A Packing List without GroupId does not hold every asset its CPLs use.
pub static IncompleteWithoutGroupId: Rule<E> = Rule {
    name: "IncompleteWithoutGroupId",
    category: Category::Reference,
    description: "A Packing List without a GroupId element holds a Composition Playlist that uses a Track File the Packing List does not hold (§5.7).",
    example: Some("A Packing List without <GroupId> lists a CPL whose <TrackFileId> is not one of its assets"),
    editions: &[checked(E::V2007, "5.7", Should).interpret("The references between assets that are checked are those of a Composition Playlist the Packing List holds to Track Files (TrackFileId); references of other assets are not followed.", None)],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &SizeMismatch,
    &ChecksumMismatch,
    &MalformedXml,
    &SignerWithoutSignature,
    &SignatureWithoutSigner,
    &SignerX509Data,
    &SignatureKeyInfoMissing,
    &SignatureNotEnveloped,
    &SignatureDigestMethod,
    &SignatureTransform,
    &SignatureCanonicalizationMethod,
    &SignatureMethod,
    &SignatureX509Data,
    &TypeNotMime,
    &IncompleteWithoutGroupId,
];
