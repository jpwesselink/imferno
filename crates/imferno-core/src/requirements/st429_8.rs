//! Requirements of SMPTE ST 429-8:2007 (Packing List).

use super::ReqStrength::{Shall, ShallNot, Should};
use super::{c, na, nc, part, x, Entry, Uncounted};
use super::{DEF, MEANING, READERS, SIGNATURE, SPECS, TODO};

pub(crate) static ENTRIES: &[Entry] = &[
    na(&["4"], Shall, "A distribution package is one Packing List with the assets that complete it", "IMF follows ST 2067-2 here, which allows packages that do not hold complete Compositions"),
    na(&["4.1"], Shall, "The standard has a unique XML namespace", SPECS),
    c(&["4.1"], Shall, "The namespace is the ST 429-8 2007 PKL namespace", &["ST2067-2/PklUnknownNamespace"]),
    na(&["4.1"], Shall, "Implementations accept any namespace prefix", READERS),
    na(&["4.1"], Shall, "The MIME type of a Packing List document is text/xml", "the package does not record the Packing List's MIME type"),
    c(&["5"], Shall, "A Packing List is an XML 1.0 document", &["MalformedXml"]),
    x(&["5"], Shall, "The top-level element is PackingList"),
    c(&["5.1"], Shall, "Each distinct Packing List has its own Id", &["ST2067-2/DuplicateUuid"]),
    x(&["5.1"], Shall, "The Id is a urn:uuid"),
    nc(&["5.2"], Shall, "AnnotationText is a human-readable description of the package", MEANING),
    na(&["5.2"], Shall, "Without a language attribute, the language is en", DEF),
    x(&["5.3"], Shall, "IconId is a urn:uuid"),
    x(&["5.4"], Shall, "IssueDate is an xs:dateTime"),
    nc(&["5.5"], Shall, "Issuer is a human-readable name of who created the Packing List", MEANING),
    na(&["5.5"], Shall, "Without a language attribute, the language is en", DEF),
    nc(&["5.6"], Shall, "Creator is a human-readable name of who or what created the Packing List", MEANING),
    na(&["5.6"], Shall, "Without a language attribute, the language is en", DEF),
    x(&["5.7"], Shall, "GroupId is a urn:uuid"),
    na(&["5.7"], Shall, "A shared GroupId tells a receiver packages may be associated", DEF),
    nc(&["5.7"], Should, "A Packing List without GroupId holds a complete set of assets", TODO),
    nc(&["5.7"], Should, "Packing Lists with the same GroupId hold related assets", "intent cannot be seen in the files"),
    na(&["5.8"], ShallNot, "The order of Asset elements carries no meaning", DEF),
    x(&["5.9"], Shall, "Signer is a ds:KeyInfoType"),
    nc(&["5.9"], Shall, "A Signer requires a Signature", TODO),
    nc(&["5.9"], Shall, "With X.509, Signer holds one X509Data with one X509IssuerSerial", SIGNATURE),
    nc(&["5.10"], Shall, "Signature holds a signature authenticating the Packing List", SIGNATURE),
    nc(&["5.10"], Shall, "A Signature requires a Signer", TODO),
    x(&["5.10"], Shall, "Signature is a ds:Signature element"),
    nc(&["5.10"], Shall, "The signature is enveloped and covers the whole Packing List", SIGNATURE),
    nc(&["5.10"], Shall, "Packing List signature: KeyInfo is present and holds the whole chain", SIGNATURE),
    nc(&["5.10"], Shall, "Packing List signature: no Object element; the Reference URI is empty", SIGNATURE),
    nc(&["5.10"], Shall, "Packing List signature: one DigestMethod, SHA-1", SIGNATURE),
    nc(&["5.10"], Shall, "Packing List signature: one Transform, enveloped-signature", SIGNATURE),
    nc(&["5.10"], Shall, "Packing List signature: canonicalization is XML C14N 2001-03-15", SIGNATURE),
    nc(&["5.10"], Shall, "Packing List signature: signature method is RSA-SHA256", SIGNATURE),
    nc(&["5.10"], Shall, "With X.509, KeyInfo carries the whole chain as X509Data elements", SIGNATURE),
    nc(&["5.10"], Shall, "Each X509Data holds one certificate, with X509IssuerSerial and X509Certificate", SIGNATURE),
    na(&["6"], Shall, "Each asset is described by an Asset element", DEF),
    part(&["6.1"], Shall, "The asset Id is a urn:uuid taken from the asset where possible", "the syntax is checked by the schema; taking the Id from the asset is checked under ST 2067-2 for CPLs and Track Files only", &["ST2067-2/AssetIdPackageUidMismatch", "ST2067-2/CplIdAssetMapMismatch"]),
    nc(&["6.2"], Shall, "Asset AnnotationText is a human-readable description", MEANING),
    na(&["6.2"], Shall, "Without a language attribute, the language is en", DEF),
    c(&["6.3"], Shall, "Hash is the Base64 SHA-1 digest of the asset", &["ChecksumMismatch"]),
    nc(&["6.5"], Shall, "Type is a valid MIME type", TODO),
    na(&["7"], Shall, "The prose takes precedence over the schema", DEF),
];

/// Rules that check what the edition states without a "shall".
pub(crate) static UNCOUNTED: &[Uncounted] = &[Uncounted {
    rule: "SizeMismatch",
    why: "§6.4 defines Size as the size of the asset in bytes, without a shall",
}];
