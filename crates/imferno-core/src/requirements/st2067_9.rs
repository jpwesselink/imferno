//! Requirements of SMPTE ST 2067-9:2018 (Sidecar Composition Map).
//!
//! The signature rules (§7.2.4, §7.2.5) are checked by the XML signature
//! verification imferno runs on CPLs, Packing Lists and SCMs alike.

use super::ReqStrength::{Shall, ShallNot, Should, ShouldNot};
use super::{c, na, nm, nm_part, x, Entry, Uncounted};
use super::{DEF, FREE_TEXT, MEANING, READERS};

pub(crate) static ENTRIES: &[Entry] = &[
    // 5 Sidecar Asset
    nm(&["5"], Shall, "A Sidecar Asset carries information associated with one or more Compositions", MEANING),
    c(&["5"], ShallNot, "No Virtual Track of its Compositions references a Sidecar Asset", &["SidecarAssetReferencedByVirtualTrack"]),
    nm(&["5"], ShouldNot, "A Sidecar Asset holds nothing essential to processing the Composition", MEANING),
    nm(&["5"], Should, "A Sidecar Asset applies to the whole Composition, not to parts of its timeline", MEANING),
    // 6 Sidecar Composition Map
    c(&["6.1"], Shall, "An SCM is an XML document with one SidecarCompositionMap element", &["MalformedXml"]),
    x(&["6.2"], Shall, "An SCM conforms to the schema of this standard").checked_by(&[
        "SidecarCompositionMapTypeElementMissing",
        "SidecarCompositionMapTypeUnexpectedElement",
        "SidecarCompositionMapTypeValueInvalid",
        "SidecarCompositionMapTypeUnexpectedAttribute",
        "PropertiesElementMissing",
        "PropertiesUnexpectedElement",
        "PropertiesValueInvalid",
        "PropertiesUnexpectedAttribute",
        "SidecarAssetListElementMissing",
        "SidecarAssetListUnexpectedElement",
        "SidecarAssetListUnexpectedAttribute",
        "SidecarAssetTypeElementMissing",
        "SidecarAssetTypeUnexpectedElement",
        "SidecarAssetTypeValueInvalid",
        "SidecarAssetTypeUnexpectedAttribute",
        "AssociatedCPLListElementMissing",
        "AssociatedCPLListUnexpectedElement",
        "AssociatedCPLListValueInvalid",
        "AssociatedCPLListUnexpectedAttribute",
        "UserTextTypeUnexpectedElement",
        "UserTextTypeValueInvalid",
        "UserTextTypeUnexpectedAttribute",
    ]),
    na(&["6.2"], Shall, "The prose takes precedence over the schema", DEF),
    na(&["6.2"], Shall, "The schema root element is as Table 1 gives it", "concerns the schema document itself"),
    c(&["6.3"], Shall, "An SCM is encoded in UTF-8", &["ST2067-2/XmlDocumentNotUtf8"]),
    // 7.2 SidecarCompositionMapType
    nm(&["7.2.2.1"], Shall, "Annotation describes the SCM", FREE_TEXT),
    nm(&["7.2.2.2"], Shall, "IssueDate is when the SCM was created", "when the document was made is not recorded anywhere else in the package"),
    nm(&["7.2.2.3"], Shall, "Issuer names who created the SCM", FREE_TEXT),
    x(&["7.2.3"], Shall, "SidecarAssetList holds SidecarAsset elements"),
    c(&["7.2.3"], Shall, "The Ids of the SidecarAssets are unique within the list", &["DuplicateAssetId"]),
    c(&["7.2.4"], Shall, "With a Signer there is a Signature", &["SignerWithoutSignature"]),
    c(&["7.2.4"], Shall, "With X.509 certificates, the Signer holds one X509Data with one X509IssuerSerial that names the signing certificate", &["SignerX509Data", "SignerNotSigningCertificate"]),
    c(&["7.2.5"], Shall, "With a Signature there is a Signer", &["SignatureWithoutSigner"]),
    c(&["7.2.5"], Shall, "The signature is enveloped and covers the whole SCM", &["SignatureDigestMismatch", "SignatureValueInvalid"]),
    // 7.3 SidecarAssetType
    c(&["7.3.1"], Shall, "Id identifies the Sidecar Asset uniquely", &["DuplicateAssetId"]),
    c(&["7.3.1"], Shall, "Id is the Id the Packing List gives the asset", &["SidecarAssetNotFound"]),
    nm_part(&["7.3.1.1"], Shall, "Each CPLId is the Id of the CPL of a Composition associated with the asset", "a CPLId with no CPL in this package is reported as a warning: the CPL may be delivered in another package", &["CplNotFound"]),
    c(&["7.3.1.1"], ShallNot, "No two CPLIds of one AssociatedCPLList are equal", &["DuplicateCplId"]),
    // 8 Delivering Sidecar Composition Maps
    c(&["8"], Shall, "An SCM references only Sidecar Assets of the same IMP", &["SidecarAssetNotFound"]),
    // 9 Processing Sidecar Composition Maps
    na(&["9"], Should, "Implementations keep elements and attributes of foreign namespaces at extension points", READERS),
];

pub(crate) static UNCOUNTED: &[Uncounted] = &[];
