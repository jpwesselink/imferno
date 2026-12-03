//! Rule table: SMPTE ST 429-8 (Packing List).
//!
//! The Packing List of an ST 2067-2:2013 IMP (2013 §7.1). Later IMF
//! editions report the Size and Hash checks under ST 2067-2 (ingest, §8.3);
//! their Packing List is still an ST 429-8 document (2016 Annex K, 2020
//! Annex J) with another namespace, Asset schema and Hash algorithm, so
//! MalformedXml, the Signer and Signature rules (§5.9, §5.10) and
//! TypeNotMime (§6.5) apply to every edition.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::Shall;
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
    editions: &[checked(E::V2007, "5.9", Shall).interpret(IMF_PKL, None)],
};

/// The Packing List has a Signature but no Signer.
pub static SignatureWithoutSigner: Rule<E> = Rule {
    name: "SignatureWithoutSigner",
    category: Category::Reference,
    description: "The Packing List has a Signature element but no Signer element (§5.10).",
    example: Some("<ds:Signature>…</ds:Signature> as a child of <PackingList>, with no <Signer>"),
    editions: &[checked(E::V2007, "5.10", Shall).interpret(IMF_PKL, None)],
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

const X509_USED: &str = "X.509 certificates are taken to be used when the Signer or the KeyInfo of the Signature holds an X509Data element. Applied to the Packing List of every IMF edition: ST 2067-2:2013 uses ST 429-8 as it is (§7.1), and ST 2067-2:2016 Annex K and 2020 Annex J make the IMF Packing List an ST 429-8 Packing List whose modifications (namespace, Asset schema, HashAlgorithm) leave Signer and Signature unchanged.";

const IMF_PKL: &str = "Applied to the Packing List of every IMF edition: ST 2067-2:2013 uses ST 429-8 as it is (§7.1), and ST 2067-2:2016 Annex K and 2020 Annex J make the IMF Packing List an ST 429-8 Packing List whose modifications (namespace, Asset schema, HashAlgorithm) leave Signer and Signature unchanged.";

/// The Signature has no KeyInfo.
pub static SignatureKeyInfoMissing: Rule<E> = Rule {
    name: "SignatureKeyInfoMissing",
    category: Category::Structure,
    description: "The Signature of the Packing List has no KeyInfo element (§5.10).",
    example: Some("<ds:Signature><ds:SignedInfo>…</ds:SignedInfo><ds:SignatureValue>…</ds:SignatureValue></ds:Signature>"),
    editions: &[checked(E::V2007, "5.10", Shall).interpret("Only the presence of KeyInfo is checked; whether it holds the entire certificate chain needs the certificates to be read, which is part of signature verification. Applied to the Packing List of every IMF edition: ST 2067-2:2013 uses ST 429-8 as it is (§7.1), and ST 2067-2:2016 Annex K and 2020 Annex J make the IMF Packing List an ST 429-8 Packing List whose modifications (namespace, Asset schema, HashAlgorithm) leave Signer and Signature unchanged.", None)],
};

/// The Signature has an Object element, or a Reference URI that is not "".
pub static SignatureNotEnveloped: Rule<E> = Rule {
    name: "SignatureNotEnveloped",
    category: Category::Structure,
    description: "The Signature of the Packing List has an Object element, or a Reference whose URI attribute is not the empty string (§5.10).",
    example: Some("<ds:Reference URI=\"#pkl\">…</ds:Reference>"),
    editions: &[checked(E::V2007, "5.10", Shall).interpret("A Reference without a URI attribute does not have it set to the empty string and is reported. Applied to the Packing List of every IMF edition: ST 2067-2:2013 uses ST 429-8 as it is (§7.1), and ST 2067-2:2016 Annex K and 2020 Annex J make the IMF Packing List an ST 429-8 Packing List whose modifications (namespace, Asset schema, HashAlgorithm) leave Signer and Signature unchanged.", None)],
};

/// A Reference does not have a single SHA-1 DigestMethod.
pub static SignatureDigestMethod: Rule<E> = Rule {
    name: "SignatureDigestMethod",
    category: Category::Structure,
    description: "A Reference of the Packing List Signature does not hold exactly one DigestMethod element with the SHA-1 algorithm (http://www.w3.org/2000/09/xmldsig#sha1) (§5.10).",
    example: Some("<ds:DigestMethod Algorithm=\"http://www.w3.org/2001/04/xmlenc#sha256\"/>"),
    editions: &[checked(E::V2007, "5.10", Shall).interpret(IMF_PKL, None)],
};

/// A Reference does not have a single enveloped-signature Transform.
pub static SignatureTransform: Rule<E> = Rule {
    name: "SignatureTransform",
    category: Category::Structure,
    description: "A Reference of the Packing List Signature does not hold exactly one Transform element with the enveloped-signature algorithm (http://www.w3.org/2000/09/xmldsig#enveloped-signature) (§5.10).",
    example: Some("<ds:Reference URI=\"\"><ds:DigestMethod …/>…</ds:Reference>  <!-- no Transform -->"),
    editions: &[checked(E::V2007, "5.10", Shall).interpret(IMF_PKL, None)],
};

/// The CanonicalizationMethod is not XML C14N 2001-03-15.
pub static SignatureCanonicalizationMethod: Rule<E> = Rule {
    name: "SignatureCanonicalizationMethod",
    category: Category::Structure,
    description: "The CanonicalizationMethod of the Packing List Signature is not http://www.w3.org/TR/2001/REC-xml-c14n-20010315 (§5.10).",
    example: Some("<ds:CanonicalizationMethod Algorithm=\"http://www.w3.org/2001/10/xml-exc-c14n#\"/>"),
    editions: &[checked(E::V2007, "5.10", Shall).interpret(IMF_PKL, None)],
};

/// The SignatureMethod is not RSA-SHA256.
pub static SignatureMethod: Rule<E> = Rule {
    name: "SignatureMethod",
    category: Category::Structure,
    description: "The SignatureMethod of the Packing List Signature is not http://www.w3.org/2001/04/xmldsig-more#rsa-sha256 (§5.10).",
    example: Some("<ds:SignatureMethod Algorithm=\"http://www.w3.org/2000/09/xmldsig#rsa-sha1\"/>"),
    editions: &[checked(E::V2007, "5.10", Shall).interpret(IMF_PKL, None)],
};

/// With X.509 certificates, the KeyInfo does not carry X509Data elements
/// of one X509IssuerSerial and one X509Certificate each.
pub static SignatureX509Data: Rule<E> = Rule {
    name: "SignatureX509Data",
    category: Category::Structure,
    description: "X.509 certificates are used, but the KeyInfo of the Packing List Signature holds no X509Data element, or an X509Data element without exactly one X509IssuerSerial and one X509Certificate (§5.10).",
    example: Some("<ds:KeyInfo><ds:X509Data><ds:X509Certificate>…</ds:X509Certificate></ds:X509Data></ds:KeyInfo>  <!-- no X509IssuerSerial -->"),
    editions: &[checked(E::V2007, "5.10", Shall).interpret("X.509 certificates are taken to be used when the Signer or the KeyInfo of the Signature holds an X509Data element. Whether the X509Data elements carry the entire chain needs the certificates to be read, which is part of signature verification. Applied to the Packing List of every IMF edition: ST 2067-2:2013 uses ST 429-8 as it is (§7.1), and ST 2067-2:2016 Annex K and 2020 Annex J make the IMF Packing List an ST 429-8 Packing List whose modifications (namespace, Asset schema, HashAlgorithm) leave Signer and Signature unchanged.", None)],
};

/// The Type of an asset is not a MIME type.
pub static TypeNotMime: Rule<E> = Rule {
    name: "TypeNotMime",
    category: Category::Metadata,
    description: "The Type of a Packing List asset is not a MIME type string (type/subtype with optional parameters, RFC 2045) (§6.5).",
    example: Some("<Type>MXF video</Type>"),
    editions: &[checked(E::V2007, "6.5", Shall).interpret("Checks the RFC 2045 syntax: a type and a subtype token separated by '/', followed by ';'-separated attribute=value parameters (a value is a token or a quoted string). Whether the type is registered is not checked. Applied to the Packing List of every IMF edition: the schema of ST 2067-2:2016 Annex K and 2020 Annex J declares Type as xs:string, but the annexes modify only the namespace, the Asset schema and HashAlgorithm, so the text of §6.5 (\"shall contain any valid MIME type string\") still applies.", None)],
};

/// The digest of the Packing List, without its Signature, differs from the DigestValue of the Signature: the Packing List was changed after it was signed (§5.10).
pub static SignatureDigestMismatch: Rule<E> = Rule {
    name: "SignatureDigestMismatch",
    category: Category::Security,
    description: "The digest of the Packing List, without its Signature, differs from the DigestValue of the Signature: the Packing List was changed after it was signed (§5.10).",
    example: Some("<Annotation> edited after signing: DigestValue 545I… but the document digests to 8Kd2…"),
    editions: &[
        checked(E::V2007, "5.10", Shall).interpret("The signature is verified as W3C XML Signature core validation specifies: Canonical XML 1.0 of the document without its Signature (the enveloped-signature transform) digested with the DigestMethod, and the SignatureValue checked with the RSA key of the signer's certificate in KeyInfo. Digests SHA-1 and SHA-256 and signature methods RSA-SHA256 and RSA-SHA1 are verified; a signature with another algorithm, or one whose certificates cannot be read, is not verified (imferno/SignatureNotValidated). Applied to the Packing List of every IMF edition, as the other Signature rules.", None),
    ],
};

/// The SignatureValue of the Packing List does not verify with the key of the signer's certificate: the signature does not authenticate the Packing List (§5.10).
pub static SignatureValueInvalid: Rule<E> = Rule {
    name: "SignatureValueInvalid",
    category: Category::Security,
    description: "The SignatureValue of the Packing List does not verify with the key of the signer's certificate: the signature does not authenticate the Packing List (§5.10).",
    example: Some("SignatureValue made with another key than the one of the certificate in KeyInfo"),
    editions: &[
        checked(E::V2007, "5.10", Shall).interpret("The signature is verified as W3C XML Signature core validation specifies: Canonical XML 1.0 of the document without its Signature (the enveloped-signature transform) digested with the DigestMethod, and the SignatureValue checked with the RSA key of the signer's certificate in KeyInfo. Digests SHA-1 and SHA-256 and signature methods RSA-SHA256 and RSA-SHA1 are verified; a signature with another algorithm, or one whose certificates cannot be read, is not verified (imferno/SignatureNotValidated). Applied to the Packing List of every IMF edition, as the other Signature rules.", None),
    ],
};

/// The KeyInfo of the Packing List Signature does not hold the entire certificate chain of the signer: an issuer's certificate is missing, or a certificate is not signed by the issuer certificate KeyInfo carries (§5.10).
pub static SignatureChainIncomplete: Rule<E> = Rule {
    name: "SignatureChainIncomplete",
    category: Category::Security,
    description: "The KeyInfo of the Packing List Signature does not hold the entire certificate chain of the signer: an issuer's certificate is missing, or a certificate is not signed by the issuer certificate KeyInfo carries (§5.10).",
    example: Some("<ds:KeyInfo> with the signer's certificate but not the certificate of its issuer"),
    editions: &[
        checked(E::V2007, "5.10", Shall).interpret("Starting from the signer's certificate, each certificate's issuer shall be among the certificates of KeyInfo and its key shall verify the certificate's signature, up to a self-signed root whose own key verifies it. Whether that root is trusted, and revocation, cannot be checked from the files.", None),
    ],
};

/// An X509IssuerSerial in the KeyInfo of the Packing List Signature does not name the X509Certificate of its X509Data: the issuer or serial number differ (§5.10).
pub static SignatureIssuerSerialMismatch: Rule<E> = Rule {
    name: "SignatureIssuerSerialMismatch",
    category: Category::Security,
    description: "An X509IssuerSerial in the KeyInfo of the Packing List Signature does not name the X509Certificate of its X509Data: the issuer or serial number differ (§5.10).",
    example: Some("<ds:X509SerialNumber>99</ds:X509SerialNumber> next to a certificate with serial number 4097"),
    editions: &[
        checked(E::V2007, "5.10", Shall).interpret("Each X509Data shall correspond to one certificate: its X509SerialNumber is compared with the certificate's serial number and its X509IssuerName (read as an RFC 2253 name, spaces and ASCII case ignored) with the certificate's issuer. An issuer name with an attribute type imferno has no OID for is not compared.", None),
    ],
};

/// The Signer of the Packing List does not identify the certificate used to sign it: its X509IssuerSerial names no certificate of KeyInfo, or one whose key does not verify the signature (§5.9).
pub static SignerNotSigningCertificate: Rule<E> = Rule {
    name: "SignerNotSigningCertificate",
    category: Category::Security,
    description: "The Signer of the Packing List does not identify the certificate used to sign it: its X509IssuerSerial names no certificate of KeyInfo, or one whose key does not verify the signature (§5.9).",
    example: Some("<Signer> names the root certificate; the signer's certificate made the signature"),
    editions: &[
        checked(E::V2007, "5.9", Shall).interpret("The Signer's X509IssuerSerial shall name a certificate of KeyInfo, and that certificate's key shall verify the SignatureValue.", None),
    ],
};

/// The Packing List Id of an Output Profile List or Sidecar Composition Map is not the Id inside it.
pub static AssetIdNotFromAsset: Rule<E> = Rule {
    name: "AssetIdNotFromAsset",
    category: Category::Reference,
    description: "The Packing List Id of an Output Profile List or a Sidecar Composition Map is not the Id element of that document, although the Id can be taken from it (§6.1).",
    example: Some("PKL <Id>urn:uuid:…01</Id> for an OPL whose <Id> is urn:uuid:…02"),
    editions: &[
        checked(E::V2007, "6.1", Shall).interpret("'Where possible' is read as: for an asset that carries its own UUID. Reported only where no edition rule of ST 2067-2 covers the Id of the document: under ST 2067-2:2013, whose Table 18 lists only the CPL and Track Files, for the Output Profile Lists and Sidecar Composition Maps of the package. Under 2016 and 2020 the Output Profile List Id is checked under ST 2067-2 (AssetIdDocumentIdMismatch); under 2020 the Sidecar Composition Map Id too. Under 2016 the Sidecar Composition Map is not in Table 19, so §7.3.1 requires a Type 5 UUID made from its SHA-1 hash (AssetIdNotType5); that rule overrides 'where possible' and the Map's own Id is not compared. CPLs and Track Files are checked under ST 2067-2 (CplIdAssetMapMismatch, AssetIdPackageUidMismatch). Other assets (fonts, images, sidecar files) carry no Id that an IMF specification defines.", None),
    ],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &AssetIdNotFromAsset,
    &SignatureDigestMismatch,
    &SignatureValueInvalid,
    &SignatureChainIncomplete,
    &SignatureIssuerSerialMismatch,
    &SignerNotSigningCertificate,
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
];
