---
title: Rule Codes
description: Every validation rule imferno checks, per spec and per edition.
---

Every finding names the rule it reports and the edition of the spec that was
applied, as a code like `ST2067-3:2016:7.2/SegmentDuration`. Use the rule
ids and codes to [configure rule severity](/guide/config).

## Code format

```
<SPEC>:<EDITION>:<CLAUSE>/<Name>
```

| Part | Meaning |
|------|---------|
| `SPEC` | SMPTE document, e.g. `ST2067-2`, `ST429-9`. `IMFERNO` for engine checks with no SMPTE source; `XSD` for schema validation. |
| `EDITION` | The edition of the spec that was **applied** (`2013`, `2016`, `2020`, …). For `XSD` the schema used (`CPL-2016`); omitted for `IMFERNO`. |
| `CLAUSE` | Clause of that edition the rule comes from (`7.2.2`, `A.2`). For `IMFERNO` a group (`Package`, `Mxf`). |
| `Name` | The rule's name, unique within the spec. |

Each rule has a stable **rule id** `SPEC/Name` (e.g. `ST2067-3/SegmentDuration`)
that does not change when a clause is corrected; the clause and severity of
each edition live in the rule's edition table below.

In the tables, each edition column shows the clause and default severity.
`—` means the edition does not contain the rule. `✓` marks a row checked
against that edition's text; `†` a clause known or suspected to be wrong.
Unmarked rows are carried over from earlier catalogues and not yet checked.

## SMPTE ST 377-1 — MXF File Format

| Rule | Description | Category | 2011 | 2019 |
|------|-------------|----------|------|------|
| `ST377-1/NotMxf` | File is not a valid MXF container. | Asset | 6.1.1✓ error | 6.1.1✓ error |
| `ST377-1/NoEssenceContainers` | MXF file contains no essence containers. | Encoding | 7.1✓ warning | 7.1✓ warning |
| `ST377-1/NonHeaderFirstPartition` | The first partition in an MXF file must be the Header partition. | Container | 6.2.5✓ error | 6.2.5✓ error |
| `ST377-1/HeaderPartitionOpen` | The header partition is Open and no Closed footer partition carries header metadata, so the MXF file is Open. | Container | 6.2.4✓ warning | 6.2.4✓ warning |
| `ST377-1/MissingHeaderMetadata` | The header partition must carry header metadata (HeaderByteCount > 0). | Container | 6.1.1✓ error | 6.1.1✓ error |
| `ST377-1/StructuralComponentDurationMissing` | A Structural Component on a Timeline Track has no Duration; it is a Best Effort property there and shall be encoded (-1 when unknown). | Container | B.8✓ error | B.8✓ error |
| `ST377-1/FileDescriptorEssenceContainerMissing` | File Descriptor: the Essence Container item (ContainerFormat) is a Required property and shall be present (Annex F.2, Req). | Container | F.2✓ error | F.2✓ error |
| `ST377-1/PrefaceEssenceContainersIncomplete` | The Preface EssenceContainers batch shall contain all values that appear in the Essence Container property of the File Descriptors of the Top-Level File Packages (Annex A.2). | Container | A.2✓ error | A.2✓ error |
| `ST377-1/PartitionEssenceContainersIncomplete` | The EssenceContainers batch of a Closed Partition Pack shall contain all values that appear in the Essence Container property of the File Descriptors of the Top-Level File Packages that describe internal essence (§7.1). | Container | 7.1✓ error | 7.1✓ error |
| `ST377-1/OpenPartitionEssenceContainersIncomplete` | The EssenceContainers batch of an Open Partition Pack should be complete and correct; it lacks a value that appears in the Essence Container property of a File Descriptor of a Top-Level File Package (§7.1). | Container | 7.1✓ warning | 7.1✓ warning |
| `ST377-1/FooterPartitionMissing` | The MXF file has no Footer Partition; it shall be present unless a Specialized Operational Pattern requires it to be absent or makes it optional (§6.2.7). | Container | 6.2.7✓ error | 6.2.7✓ error |
| `ST377-1/RunInPresent` | A Run-In precedes the Header Partition; a Run-In shall not be present in Generalized Operational Patterns (§6.2.1). | Container | 6.2.1✓ error | 6.2.1✓ error |
| `ST377-1/OperationalPatternMarkerBit` | Bit 0 of byte 15 (the qualifier byte) of a Generalized Operational Pattern UL is the marker bit and shall be 1 (§8.3.3 Table 11). | Container | 8.3.3✓ error | 8.3.3✓ error |
| `ST377-1/SequenceDurationMismatch` | The Duration of a Sequence strongly referenced from a Timeline Track shall equal the sum of the Durations of all its Structural Components (Annex B.9). | Container | B.9✓ error | B.9✓ error |
| `ST377-1/StaticTrackComponentDuration` | If a Structural Component is strongly referenced from a Static Track, its Duration property shall be omitted (Annex B.8). | Container | B.8✓ error | B.8✓ error |
| `ST377-1/StaticTrackDmComponentDuration` | DM Source Clips and DM Segments in a Static Track shall not have a Duration property (Annex B.27). | Container | B.27✓ error | B.27✓ error |
| `ST377-1/PrimerPackNotFirst` | The Header Metadata shall start with the Primer Pack; at most one KLV Fill item may separate it from the Partition Pack (§9.1). | Container | 9.1✓ error | 9.1✓ error |
| `ST377-1/PrefaceNotRoot` | The first Header Metadata Set after the Primer Pack shall be the Preface Set, the root of the strong reference tree that references all other sets (§9.5.1). | Container | 9.5.1✓ error | 9.5.1✓ error |
| `ST377-1/ContentStorageMissing` | The Preface shall carry its Content Storage strong reference (Annex A.2, Req). | Container | A.2✓ error | A.2✓ error |
| `ST377-1/ContentStorageNotSingle` | The Preface shall directly or indirectly strongly reference all other Header Metadata sets (§9.5.1); a second Content Storage set cannot be referenced. | Container | 9.5.1✓ error | 9.5.1✓ error |
| `ST377-1/TrackSequenceMissing` | A Track shall carry its Sequence, the strong reference to its Sequence set (Annex B.6, Req). | Container | B.6✓ error | B.6✓ error |
| `ST377-1/ThisPartitionOffset` | ThisPartition shall specify the byte offset of the start of the partition relative to the start of the Header Partition; in the Header Partition it shall be zero (§7.1). | Container | 7.1✓ error | 7.1✓ error |
| `ST377-1/HeaderPreviousPartitionNotZero` | The value of the PreviousPartition property of the Header Partition Pack shall be zero (§7.2.2). | Container | 7.2.2✓ error | 7.2.2✓ error |
| `ST377-1/IndexEditRateNotTrackEditRate` | The Index Edit Rate of an Index Table Segment is the Edit Rate copied from the Essence Tracks of the Essence Container (§11.2.3 Table 26): a segment of the file gives another rate than the Essence Track of the top-level File Package. | Container | 11.2.3✓ warning | 11.2.3✓ warning |

## SMPTE ST 377-4 — MXF Multichannel Audio Labeling

| Rule | Description | Category | 2012 | 2021 |
|------|-------------|----------|------|------|
| `ST377-4/MCALinkIDMissing` | Every MCA label sub-descriptor (AudioChannel, SoundfieldGroup, GroupOfSoundfieldGroups and the ST 2067-201 IAB Soundfield label) shall carry an MCALinkID (§6.3 Table 3, Req). | Audio | 6.3✓ error | 6.3✓ error |
| `ST377-4/SoundfieldGroupLinkIDMismatch` | AudioChannelLabelSubDescriptor SoundfieldGroupLinkID shall be the MCALinkID of the SoundfieldGroupLabelSubDescriptor the channel belongs to; no SoundfieldGroup in the file carries it (§6.4.1). | Audio | 6.4.1✓ error | 6.4.1✓ error |
| `ST377-4/MCALinkIDNotUnique` | Two MCA label sub-descriptors in one file carry the same MCALinkID; it shall uniquely identify the Audio Channel, Soundfield Group or Group of Soundfield Groups instance (§6.3.2). | Audio | 6.3.2✓ error | 6.3.2✓ error |
| `ST377-4/MCATagSymbolSyntax` | MCATagSymbol shall be 2 to 8 alphanumeric characters starting with an alpha character (§6.3.3). | Audio | 6.3.3✓ error | 6.3.3✓ error |
| `ST377-4/SoundfieldGroupUnreferenced` | A SoundfieldGroupLabelSubDescriptor shall be referenced by one or more AudioChannelLabelSubDescriptors (2012 §5.1.2, 2021 §5.1.2.1). | Audio | 5.1.2✓ error | 5.1.2.1✓ error |
| `ST377-4/RFC5646SpokenLanguageSyntax` | The RFC 5646 Spoken Language item value shall be a hyphen-separated ISO-8 string conforming to RFC 5646 (2012 §6.3.6); it is an ISO7 string conforming to RFC 5646 (2021 §6.3.6): the value of an MCA label sub-descriptor is not a well-formed RFC 5646 language tag. | Audio | 6.3.6✓ error | 6.3.6✓ warning |

## SMPTE ST 429-6 — MXF Track File Essence Encryption

| Rule | Description | Category | 2006 |
|------|-------------|----------|------|
| `ST429-6/EncryptedContainerLabelMissing` | A Track File holds encrypted triplets, but its Preface or a partition pack does not list the Encrypted Essence Container label 060e2b34.04010107.0d010301.020b0100 (§4). | Security | 4✓ error |
| `ST429-6/FileDescriptorContainerEncrypted` | The File Descriptor of an encrypted Track File names the Encrypted Essence Container label, where it shall keep the label of the plaintext essence (§4). | Security | 4✓ error |
| `ST429-6/CryptographicFrameworkLabelMissing` | An encrypted Track File's Preface does not list the Cryptographic Framework label 060e2b34.04010107.0d010401.02010100 among its DM schemes (§5). | Security | 5✓ error |
| `ST429-6/CryptographicContextMissing` | A Track File holds encrypted triplets but its header metadata carries no Cryptographic Context (§5). | Security | 5✓ error |
| `ST429-6/CipherAlgorithmNotListed` | A Cryptographic Context names a cipher algorithm other than 'no cipher' or AES-CBC with a 128-bit key (§6.5 Table 7). | Security | 6.5✓ error |
| `ST429-6/MicAlgorithmNotListed` | A Cryptographic Context names a MIC algorithm other than 'no MIC' or HMAC-SHA1 with a 128-bit key (§6.6 Table 8). | Security | 6.6✓ error |
| `ST429-6/ContextLinkUnknown` | An encrypted triplet's Cryptographic Context Link names no Cryptographic Context of the Track File (§7.3). | Security | 7.3✓ warning |
| `ST429-6/TripletContextsDiffer` | The encrypted triplets of one Track File refer to different Cryptographic Contexts; one key, and so one context, shall be used for an essence track (§8.1). | Security | 8.1✓ error |
| `ST429-6/PlaintextOffsetBeyondSourceLength` | An encrypted triplet's Plaintext Offset is greater than its Source Length (§7.4). | Security | 7.4✓ error |
| `ST429-6/SourceKeyNotEssenceElement` | An encrypted triplet's Source Key is not the key of an essence element of the Generic Container the File Descriptor names (§7.5). | Security | 7.5✓ warning |
| `ST429-6/TripletOptionalItems` | An encrypted triplet ends before its Track File ID, Sequence Number or MIC item, carries a MIC without the Track File ID and Sequence Number or those without a MIC, or one of them has the wrong length (§7.8). | Security | 7.8✓ error |
| `ST429-6/TrackFileIdNotConstant` | The encrypted triplets of one Track File carry different Track File IDs (§7.8). | Security | 7.8✓ error |
| `ST429-6/SequenceNumberNotIncrementing` | The Sequence Numbers of successive encrypted triplets of a Track File do not increase by one (§7.9). | Security | 7.9✓ error |
| `ST429-6/SequenceNumberFirstNotOne` | The first encrypted triplet of a Track File does not have Sequence Number 1 (§7.9, should). | Security | 7.9✓ warning |

## SMPTE ST 429-8 — Packing List

| Rule | Description | Category | 2007 |
|------|-------------|----------|------|
| `ST429-8/AssetIdNotFromAsset` | The Packing List Id of an Output Profile List or a Sidecar Composition Map is not the Id element of that document, although the Id can be taken from it (§6.1). | Reference | 6.1✓ error |
| `ST429-8/SignatureDigestMismatch` | The digest of the Packing List, without its Signature, differs from the DigestValue of the Signature: the Packing List was changed after it was signed (§5.10). | Security | 5.10✓ error |
| `ST429-8/SignatureValueInvalid` | The SignatureValue of the Packing List does not verify with the key of the signer's certificate: the signature does not authenticate the Packing List (§5.10). | Security | 5.10✓ error |
| `ST429-8/SignatureChainIncomplete` | The KeyInfo of the Packing List Signature does not hold the entire certificate chain of the signer: an issuer's certificate is missing, or a certificate is not signed by the issuer certificate KeyInfo carries (§5.10). | Security | 5.10✓ error |
| `ST429-8/SignatureIssuerSerialMismatch` | An X509IssuerSerial in the KeyInfo of the Packing List Signature does not name the X509Certificate of its X509Data: the issuer or serial number differ (§5.10). | Security | 5.10✓ error |
| `ST429-8/SignerNotSigningCertificate` | The Signer of the Packing List does not identify the certificate used to sign it: its X509IssuerSerial names no certificate of KeyInfo, or one whose key does not verify the signature (§5.9). | Security | 5.9✓ error |
| `ST429-8/SizeMismatch` | The asset's size differs from the Size element the Packing List declares for it. | Asset | 6.4✓ error |
| `ST429-8/ChecksumMismatch` | The asset's SHA-1 message digest differs from the Hash element the Packing List declares for it. | Asset | 6.3✓ error |
| `ST429-8/MalformedXml` | The Packing List document is not a well-formed XML 1.0 document (§5). | Structure | 5✓ error |
| `ST429-8/SignerWithoutSignature` | The Packing List has a Signer element but no Signature element (§5.9). | Reference | 5.9✓ error |
| `ST429-8/SignatureWithoutSigner` | The Packing List has a Signature element but no Signer element (§5.10). | Reference | 5.10✓ error |
| `ST429-8/SignerX509Data` | X.509 certificates are used, but the Signer of the Packing List does not hold exactly one X509Data element with exactly one X509IssuerSerial element (§5.9). | Structure | 5.9✓ error |
| `ST429-8/SignatureKeyInfoMissing` | The Signature of the Packing List has no KeyInfo element (§5.10). | Structure | 5.10✓ error |
| `ST429-8/SignatureNotEnveloped` | The Signature of the Packing List has an Object element, or a Reference whose URI attribute is not the empty string (§5.10). | Structure | 5.10✓ error |
| `ST429-8/SignatureDigestMethod` | A Reference of the Packing List Signature does not hold exactly one DigestMethod element with the SHA-1 algorithm (http://www.w3.org/2000/09/xmldsig#sha1) (§5.10). | Structure | 5.10✓ error |
| `ST429-8/SignatureTransform` | A Reference of the Packing List Signature does not hold exactly one Transform element with the enveloped-signature algorithm (http://www.w3.org/2000/09/xmldsig#enveloped-signature) (§5.10). | Structure | 5.10✓ error |
| `ST429-8/SignatureCanonicalizationMethod` | The CanonicalizationMethod of the Packing List Signature is not http://www.w3.org/TR/2001/REC-xml-c14n-20010315 (§5.10). | Structure | 5.10✓ error |
| `ST429-8/SignatureMethod` | The SignatureMethod of the Packing List Signature is not http://www.w3.org/2001/04/xmldsig-more#rsa-sha256 (§5.10). | Structure | 5.10✓ error |
| `ST429-8/SignatureX509Data` | X.509 certificates are used, but the KeyInfo of the Packing List Signature holds no X509Data element, or an X509Data element without exactly one X509IssuerSerial and one X509Certificate (§5.10). | Structure | 5.10✓ error |
| `ST429-8/TypeNotMime` | The Type of a Packing List asset is not a MIME type string (type/subtype with optional parameters, RFC 2045) (§6.5). | Metadata | 6.5✓ error |

## SMPTE ST 429-9 — Asset Mapping and File Segmentation

| Rule | Description | Category | 2014 |
|------|-------------|----------|------|
| `ST429-9/AssetMapFolderNameTooLong` | The name of the folder that holds the Asset Map is longer than 100 characters (Annex A.4). | Structure | A.4✓ error |
| `ST429-9/AssetListEmpty` | The Asset Map's AssetList contains no Asset element (the §11 schema requires one or more). | Structure | 11✓ critical |
| `ST429-9/VolindexMissing` | No volume-index document found in the package root. | Structure | 8✓ info |
| `ST429-9/MalformedXml` | The VOLINDEX.xml document is not well-formed XML. | Structure | 8✓ warning |
| `ST429-9/PathNotRelative` | Asset Map Path is not a relative-path reference without query or fragment (Basic Map Profile v2). | Structure | A.2✓ error |
| `ST429-9/PathCharacters` | Asset Map Path segment uses characters other than a-z, A-Z, 0-9, dash, underscore and period (Basic Map Profile v2). | Structure | A.2✓ error |
| `ST429-9/PathTooLong` | Asset Map Path or one of its segments is longer than 100 characters (Basic Map Profile v2). | Structure | A.2✓ error |
| `ST429-9/PathTooManySegments` | Asset Map Path has more than 10 segments (Basic Map Profile v2). | Structure | A.2✓ error |
| `ST429-9/PathDuplicate` | Two Asset Map Paths are identical regardless of case (Basic Map Profile v2). | Structure | A.2✓ error |
| `ST429-9/AssetMapFileName` | The Asset Map file is not named exactly ASSETMAP.xml (Basic Map Profile v2). | Structure | A.4✓ error |
| `ST429-9/AssetMapHasNoPackingList` | AssetMap declares no asset as a PackingList (ST 429-9 §6.3). | Structure | 6.3✓ critical |
| `ST429-9/PklIdNotInAssetMap` | PKL document Id is not declared as a PackingList asset in the AssetMap. | Reference | 6.3✓ error |
| `ST429-9/AssetMapMalformedXml` | The ASSETMAP.xml document is not well-formed XML. | Structure | 11✓ error |
| `ST429-9/PackingListFlagNotPkl` | An Asset Map asset flagged as a Packing List is not a Packing List document (§6.3). | Structure | 6.3✓ error |
| `ST429-9/VolumeCountNotOne` | The Asset Map VolumeCount element is not 1 (§5.4). | Structure | 5.4✓ error |
| `ST429-9/ChunkCountNotOne` | An Asset Map ChunkList does not contain exactly one Chunk element (§6.4). | Structure | 6.4✓ error |
| `ST429-9/ChunkVolumeIndexNotOne` | A Chunk VolumeIndex element is present and not 1 (§7.2). | Structure | 7.2✓ error |
| `ST429-9/ChunkOffsetNotZero` | A Chunk Offset element is present and not 0 (§7.3). | Structure | 7.3✓ error |
| `ST429-9/ChunkLengthMismatch` | A Chunk Length element is present and not the length in bytes of the asset (§7.4). | Structure | 7.4✓ error |
| `ST429-9/SymbolicLink` | An Asset Map Path resolves through a symbolic link, which should not be used (Basic Map Profile v2). | Structure | A.2✓ warning |
| `ST429-9/AssetMapNamespace` | The root element of the Asset Map is not in the namespace http://www.smpte-ra.org/schemas/429-9/2007/AM (§4.2). | Structure | 4.2✓ error |
| `ST429-9/MultipleAssetMaps` | A folder below the folder of the Asset Map that holds assets the Asset Map references (or lies on the way to them) holds another file named ASSETMAP.xml, so the Mapped File Set (Annex A.1) holds more than one Asset Map (Clause 5). | Structure | 5✓ error |
| `ST429-9/PathCase` | An Asset Map Path names a file or folder with a different case than it has on disk (Annex A.2). | Structure | A.2✓ error |
| `ST429-9/AssetMapNotUtf8` | The Asset Map is not encoded in UTF-8: its bytes are not UTF-8 text, or its XML declaration names another encoding (Annex A.3). | Structure | A.3✓ error |

## SMPTE ST 430-2 — Digital Certificate

| Rule | Description | Category | 2006 | 2017 |
|------|-------------|----------|------|------|
| `ST430-2/CertificateNotVersion3` | A certificate of the signer is not an X.509 version 3 certificate (§5.2). | Security | 5.2✓ error | 5.2✓ error |
| `ST430-2/CertificateSignatureAlgorithm` | A certificate of the signer is not signed with sha256WithRSAEncryption, or the signature algorithm inside and outside its signed part differ (§5.2). | Security | 5.2✓ error | 5.2✓ error |
| `ST430-2/CertificatePublicKey` | The public key of a certificate of the signer is not an RSA key with a 2048-bit modulus and public exponent 65537 (§5.2). | Security | 5.2✓ error | 5.2✓ error |
| `ST430-2/CertificateSerialNumber` | The serial number of a certificate of the signer is not an unsigned integer of 64 bits or less (§5.2). | Security | 5.2✓ error | 5.2✓ error |
| `ST430-2/CertificateValidityEncoding` | A validity date of a certificate of the signer is not encoded as UTCTime (through 2049) or GeneralizedTime (2050 and later) (§5.2). | Security | 5.2✓ error | 5.2✓ error |
| `ST430-2/CertificateRequiredExtensionMissing` | A certificate of the signer lacks the AuthorityKeyIdentifier, KeyUsage or BasicConstraints extension, which all certificates, root certificates included, shall have (§5.2). | Security | 5.2✓ error | 5.2✓ error |
| `ST430-2/CertificateUnknownCriticalExtension` | A certificate of the signer has an extension marked critical that ST 430-2 does not define, so a conforming device rejects it (§6.2). | Security | 6.2✓ warning | 6.2✓ warning |
| `ST430-2/CertificateBasicConstraints` | The BasicConstraints of a certificate of the signer do not fit it: with CA true a PathLenConstraint shall be present and large enough for the certificate signing certificates below it in the chain; with CA false PathLenConstraint shall be absent or zero, and the certificate shall not sign another certificate of the chain (§5.2). | Security | 5.2✓ error | 5.2✓ error |
| `ST430-2/CertificateKeyUsage` | The KeyUsage of a certificate of the signer does not fit its CA attribute: with CA true keyCertSign is set and no other flag but cRLSign; with CA false neither keyCertSign nor cRLSign is set, and digitalSignature and keyEncipherment are (2006: both; 2017: either or both) (§6.2 rule 6). | Security | 6.2✓ error | 6.2✓ error |
| `ST430-2/CertificateCaCrlSign` | A CA certificate of the signer has the cRLSign KeyUsage flag besides keyCertSign; Table 2 allows only keyCertSign (§5.2). | Security | 5.2✓ warning | 5.2✓ warning |
| `ST430-2/CertificateSigningCertificateIsCa` | The certificate that signed the document is a CA certificate (BasicConstraints CA true), not a leaf certificate (Annex B). | Security | B✓ info | B✓ info |
| `ST430-2/CertificateNameAttributes` | The subject or issuer name of a certificate of the signer does not hold exactly one dnQualifier, OrganizationName, OrganizationUnitName and CommonName, each a PrintableString, or holds a CountryName (§5.3). | Security | 5.3✓ error | 5.3✓ error |
| `ST430-2/CertificateOrganizationNameMismatch` | The OrganizationName in the issuer name of a certificate of the signer is not the one in its subject name: all certificates that chain back to one root have the same OrganizationName (§5.3.2). | Security | 5.3.2✓ error | 5.3.2✓ error |
| `ST430-2/CertificateCommonNameRoles` | The CommonName of a certificate of the signer is not a list of roles (words of letters separated by single spaces) and a period followed by a label, or a leaf certificate (CA false) names no role (§5.3.4). | Security | 5.3.4✓ error | 5.3.4✓ error |
| `ST430-2/CertificateDnQualifier` | The dnQualifier of the subject name of a certificate of the signer is not the base64 SHA-1 thumbprint of its public key, or the dnQualifier of its issuer name is not the thumbprint of the key in the issuer's certificate (§5.3.1). | Security | 5.3.1✓ error | 5.3.1✓ error |
| `ST430-2/CertificateAuthorityKeyIdentifier` | The AuthorityKeyIdentifier of a certificate of the signer does not identify the certificate of its issuer in KeyInfo, so a device that looks up the issuer by it does not find it (§6.2). | Security | 6.2✓ error | 6.2✓ error |
| `ST430-2/CertificateValidityNotNested` | The validity period of a certificate of the signer is not within the validity period of its issuer's certificate (§6.2). | Security | 6.2✓ error | 6.2✓ error |
| `ST430-2/CertificateNotUnique` | Two different certificates in the signatures of the package have the same issuer name and serial number, or the same subject name with different public keys (§5.2). | Security | 5.2✓ warning | 5.2✓ warning |

## SMPTE ST 2065-5 — ACES in the MXF Generic Container

| Rule | Description | Category | 2016 |
|------|-------------|----------|------|
| `ST2065-5/PictureElementKey` | The picture element key shall be the frame-wrapped ACES picture element key (060e2b34.01020101.0d010301.15cc12nn) or the clip-wrapped one (15cc13nn) (§7.1). | Video | 7.1✓ error |
| `ST2065-5/ImageSizeNotConstant` | The size in bytes of all ACES images in the essence container shall be identical (§6). | Video | 6✓ error |

## SMPTE ST 2067-2 — Core Constraints

| Rule | Description | Category | 2013 | 2016 | 2020 |
|------|-------------|----------|------|------|------|
| `ST2067-2/SignatureKeyInfoMissing` | The Signature of the CPL has no KeyInfo element (§6.9). | Structure | 6.9✓ error | 6.9✓ error | 6.9✓ error |
| `ST2067-2/SignatureNotEnveloped` | The Signature of the CPL has an Object element, or a Reference whose URI attribute is not the empty string (§6.9). | Structure | 6.9✓ error | 6.9✓ error | 6.9✓ error |
| `ST2067-2/SignatureDigestMethod` | A Reference of the CPL Signature does not hold exactly one DigestMethod element with the SHA-256 algorithm (http://www.w3.org/2001/04/xmlenc#sha256) (§6.9). | Structure | 6.9✓ error | 6.9✓ error | 6.9✓ error |
| `ST2067-2/SignatureTransform` | A Reference of the CPL Signature does not hold exactly one Transform element with the enveloped-signature algorithm (http://www.w3.org/2000/09/xmldsig#enveloped-signature) (§6.9). | Structure | 6.9✓ error | 6.9✓ error | 6.9✓ error |
| `ST2067-2/SignatureCanonicalizationMethod` | The CanonicalizationMethod of the CPL Signature is not http://www.w3.org/TR/2001/REC-xml-c14n-20010315 (§6.9). | Structure | 6.9✓ error | 6.9✓ error | 6.9✓ error |
| `ST2067-2/SignatureMethod` | The SignatureMethod of the CPL Signature is not http://www.w3.org/2001/04/xmldsig-more#rsa-sha256 (§6.9). | Structure | 6.9✓ error | 6.9✓ error | 6.9✓ error |
| `ST2067-2/SignatureX509Data` | X.509 certificates are used, but the KeyInfo of the CPL Signature holds no X509Data element, or an X509Data element without exactly one X509IssuerSerial and one X509Certificate (§6.9). | Structure | 6.9✓ error | 6.9✓ error | 6.9✓ error |
| `ST2067-2/SignatureChainIncomplete` | The KeyInfo of the CPL Signature does not hold the entire certificate chain of the signer: an issuer's certificate is missing, or a certificate is not signed by the issuer certificate KeyInfo carries (§6.9). | Security | 6.9✓ error | 6.9✓ error | 6.9✓ error |
| `ST2067-2/SignatureIssuerSerialMismatch` | An X509IssuerSerial in the KeyInfo of the CPL Signature does not name the X509Certificate of its X509Data: the issuer or serial number differ (§6.9). | Security | 6.9✓ error | 6.9✓ error | 6.9✓ error |
| `ST2067-2/SignatureIssuerName` | An X509IssuerName of the CPL (in the Signer or in KeyInfo) is not a distinguished name in the RFC 2253 string form (§6.9). | Structure | 6.9✓ error | 6.9✓ error | 6.9✓ error |
| `ST2067-2/NotImfCompositionPlaylist` | The CPL is not an IMF Composition Playlist: its namespace is not an ST 2067-3 namespace (e.g. a D-Cinema ST 429-7 CPL). No ST 2067-3, Core Constraints or application rules are applied to it. | Structure | 6.1✓ error | 6.1✓ error | 6.1✓ error |
| `ST2067-2/ApplicationCplMismatch` | The CPL's ApplicationIdentification lists an Application (ST 2067-20, ST 2067-21, ST 2067-50) whose dated references lead to a Composition Playlist of another ST 2067-3 edition than the CPL's namespace (e.g. App #2E 2016 → ST 2067-20:2016 → ST 2067-2:2016 → ST 2067-3:2016, in a CPL in the ST 2067-3:2013 namespace). Reported as an interpretation; the CPL's editions are still those its own contents name. | Structure | 6.1✓ warning | 6.1✓ warning | 6.1✓ warning |
| `ST2067-2/ApplicationIdentificationMissing` | The ExtensionProperties element of the CPL shall include a single instance of the ApplicationIdentification element; it has none. | Structure | 6.1✓ error | 6.1✓ error | 6.1✓ error |
| `ST2067-2/ApplicationIdentificationDuplicate` | The ExtensionProperties element of the CPL shall include a single instance of the ApplicationIdentification element; it has more than one. | Structure | 6.1✓ error | 6.1✓ error | 6.1✓ error |
| `ST2067-2/PklMalformedXml` | A Packing List document is not well-formed XML. | Structure | 7.1✓ error | K✓ error | J✓ error |
| `ST2067-2/NoPackingList` | The package has no Packing List: the Asset Map locates no asset that is a Packing List. | Structure | 7.1✓ critical | —✓ | —✓ |
| `ST2067-2/NoCpls` | The package holds no Composition Playlist: an IMP consists of one Packing List and the assets it references, which need not include one. | Structure | —✓ | 7.2.1✓ info | 7.2✓ info |
| `ST2067-2/SizeMismatch` | Declared file size does not match the on-disk size. | Asset | —✓ | K✓ error | J✓ error |
| `ST2067-2/FileNotFound` | A referenced asset file is not present at the declared path. | Asset | 7.1✓ error | 7.2.1✓ error | 7.2✓ error |
| `ST2067-2/ChecksumMismatch` | File hash does not match the declared SHA-1/SHA-256 checksum. | Asset | —✓ | K✓ error | J✓ error |
| `ST2067-2/PackingListsDisagreeOnAsset` | Two Packing Lists give the same asset Id a different Size, or a different Hash of the same algorithm. | Asset | 7.2✓ error | 7.3.1✓ warning | 7.3.1✓ warning |
| `ST2067-2/UnresolvedUuid` | An asset listed in the Packing List is not in the AssetMap. | Reference | —✓ | 8.3✓ warning | 8.3✓ warning |
| `ST2067-2/TrackFileNotInPackage` | A CPL track file is not in this package; an IMP need not contain complete compositions (e.g. a supplemental package referring to the original version). | Reference | 7.6✓ info | 7.2.3✓ info | 7.2✓ info |
| `ST2067-2/DuplicateUuid` | Two or more assets within the package share the same UUID. | Reference | 7.2✓ error | 7.3.1✓ error | 7.3.1✓ error |
| `ST2067-2/PklUnknownNamespace` | PKL document namespace is not the Packing List namespace of the edition: ST 429-8 (2013 §7.1), http://www.smpte-ra.org/schemas/2067-2/2016/PKL (2016 Annex K, 2020 Annex J). | Structure | 7.1✓ error | K✓ error | J✓ error |
| `ST2067-2/VirtualTrackEditRate` | All resources in a virtual track shall have the same edit rate. | Timing | 6.3✓ error | 6.3✓ error | 6.3✓ error |
| `ST2067-2/TimedTextSampleRate` | DCTimedTextDescriptor SampleRate is missing. | Subtitle | 5.4.2✓ error | 5.4.2✓ error | 5.4.2✓ error |
| `ST2067-2/TimedTextEmptyLanguageTag` | The RFC 5646 Language Tag List item shall contain a list of one or more Language Tags, RFC5646LanguageTagList = Language-Tag *( "," Language-Tag ); an empty list or an empty item does not follow that syntax (2013, 2016 Annex I; 2020 Annex H). | Subtitle | I✓ error | I✓ error | H✓ error |
| `ST2067-2/TimedTextMalformedLanguageTag` | The RFC 5646 Language Tag List item shall contain a list of one or more Language Tags (as specified in IETF RFC 5646) (2013, 2016 Annex I; 2020 Annex H). | Subtitle | I✓ error | I✓ error | H✓ error |
| `ST2067-2/AudioSampleRate` | WAVEPCMDescriptor has no AudioSampleRate or SampleRate. | Audio | 5.3.4.1✓ error | 5.3.4.1✓ error | 5.3.4.1✓ error |
| `ST2067-2/ChannelCount` | WAVEPCMDescriptor ChannelCount is missing. | Audio | 5.3.4.1✓ error | 5.3.4.1✓ error | 5.3.4.1✓ error |
| `ST2067-2/ChannelCountZero` | WAVEPCMDescriptor ChannelCount is zero. | Audio | 5.3.2.1✓ error | 5.3.2.1✓ error | 5.3.2.1✓ error |
| `ST2067-2/MCASubDescriptors` | WAVEPCMDescriptor has no MCA SubDescriptors. | Audio | 5.3.6.2✓ error | 5.3.6.2✓ error | 5.3.6.2✓ error |
| `ST2067-2/SoundfieldGroup` | WAVEPCMDescriptor SubDescriptors missing SoundfieldGroupLabelSubDescriptor. | Audio | 5.3.6.3✓ error | 5.3.6.3✓ error | 5.3.6.3✓ error |
| `ST2067-2/MCATagSymbol` | SoundfieldGroupLabelSubDescriptor is missing MCATagSymbol. | Audio | 5.3.6.1✓ error | 5.3.6.1✓ error | 5.3.6.1✓ error |
| `ST2067-2/SoundfieldChannelCount` | WAVEPCMDescriptor.ChannelCount exceeds the number of channels of its soundfield group (a subset is allowed). | Audio | 5.3.6.6✓ error | 5.3.6.6✓ error | 5.3.6.6✓ error |
| `ST2067-2/EssenceDescriptorList` | EssenceDescriptorList is absent: the File Descriptor of every Track File the CPL references shall be mapped to an EssenceDescriptor (§6.8). | Structure | 6.8✓ error | 6.8✓ error | 6.8✓ error |
| `ST2067-2/EssenceDescriptorContainerFormatMissing` | An EssenceDescriptor lacks ContainerFormat: the entire File Descriptor structure of each referenced Track File shall be mapped to its EssenceDescriptor (§6.8), and Essence Container is a Required File Descriptor item (ST 377-1 Annex F.2). | Data | 6.8✓ error | 6.8✓ error | 6.8✓ error |
| `ST2067-2/EssenceDescriptorDiffersFromTrackFile` | The entire File Descriptor structure (including Sub Descriptors) referenced by the top-level File Package of each Track File referenced by the Composition Playlist shall be mapped to a single EssenceDescriptor element (§6.8): the EssenceDescriptor a Resource references differs from the File Descriptor of its Track File. | Audio | 6.8✓ error | 6.8✓ error | 6.8✓ error |
| `ST2067-2/CplIdAssetMapMismatch` | An AssetMap asset points at a CPL file whose Id differs from the asset Id. | Reference | 7.2✓ error | 7.3.1✓ error | 7.3.1✓ error |
| `ST2067-2/OperationalPatternNotOP1A` | MXF essence Operational Pattern UL is not OP1a (ST 378:2004). | Container | 5.1.1✓ error | 5.1.1✓ error | 5.1.1✓ error |
| `ST2067-2/SoundDescriptorNotWAVEPCM` | Audio essence descriptor must be WAVEPCMDescriptor. | Audio | 5.3.4.1✓ error | 5.3.4.1✓ error | 5.3.4.1✓ error |
| `ST2067-2/AudioSampleRateUnsupported` | AudioSampleRate must be 48000 Hz or 96000 Hz. | Audio | 5.3.2.2✓ error | 5.3.2.2✓ error | 5.3.2.2✓ error |
| `ST2067-2/QuantizationBitsNot24` | QuantizationBits must be 24. | Audio | 5.3.2.3✓ error | 5.3.2.3✓ error | 5.3.2.3✓ error |
| `ST2067-2/ChannelLabelCountMismatch` | Number of AudioChannelLabelSubDescriptors must equal ChannelCount. | Audio | 5.3.6.2✓ error | 5.3.6.2✓ error | 5.3.6.2✓ error |
| `ST2067-2/MCAChannelIDMissing` | MCAChannelID shall be present per channel (channel 1 may omit it) — §5.3.6.5 Table 7. | Audio | —✓ | 5.3.6.5✓ error | 5.3.6.5✓ error |
| `ST2067-2/SoundFieldGroupLabelCount` | Exactly one SoundfieldGroupLabelSubDescriptor is required per WAVEPCMDescriptor. | Audio | 5.3.6.3✓ error | 5.3.6.3✓ error | 5.3.6.3✓ error |
| `ST2067-2/SoundfieldGroupLinkIDMissing` | Every AudioChannelLabelSubDescriptor shall carry a SoundfieldGroupLinkID (§5.3.6.5 Table 7). | Audio | 5.3.6.5✓ error | 5.3.6.5✓ error | 5.3.6.5✓ error |
| `ST2067-2/AudioNotClipWrapped` | Audio essence must be Wave Clip-Wrapped (ST 382 §10). | Container | 5.3.3✓ error | 5.3.3✓ error | 5.3.3✓ error |
| `ST2067-2/RFC5646SpokenLanguageMissing` | Audio descriptor should carry an RFC-5646 spoken language tag. | Audio | 5.3.6.5✓ warning | 5.3.6.5✓ warning | 5.3.6.5✓ warning |
| `ST2067-2/ChannelAssignmentMissing` | ChannelAssignment shall be present on the audio essence descriptor (§5.3.4.2). | Audio | 5.3.4.2✓ error | 5.3.4.2✓ error | 5.3.4.2✓ error |
| `ST2067-2/ChannelAssignmentNotMCA` | ChannelAssignment shall equal the ST 2067-2 Table 5 channel-assignment label UL. | Audio | 5.3.4.2✓ error | 5.3.4.2✓ error | 5.3.4.2✓ error |
| `ST2067-2/SoundfieldGroupMissingMCATitle` | SoundfieldGroupLabelSubDescriptor shall carry MCATitle (§5.3.6.5 Table 7). | Audio | 5.3.6.5✓ error | 5.3.6.5✓ error | 5.3.6.5✓ error |
| `ST2067-2/SoundfieldGroupMissingMCATitleVersion` | SoundfieldGroupLabelSubDescriptor shall carry MCATitleVersion (§5.3.6.5 Table 7). | Audio | 5.3.6.5✓ error | 5.3.6.5✓ error | 5.3.6.5✓ error |
| `ST2067-2/SoundfieldGroupMissingMCAAudioContentKind` | SoundfieldGroupLabelSubDescriptor shall carry MCAAudioContentKind (§5.3.6.5 Table 7). | Audio | 5.3.6.5✓ error | 5.3.6.5✓ error | 5.3.6.5✓ error |
| `ST2067-2/SoundfieldGroupMissingMCAAudioElementKind` | SoundfieldGroupLabelSubDescriptor shall carry MCAAudioElementKind (§5.3.6.5 Table 7). | Audio | 5.3.6.5✓ error | 5.3.6.5✓ error | 5.3.6.5✓ error |
| `ST2067-2/MCATagNameMissing` | AudioChannel, SoundfieldGroup and GroupOfSoundfieldGroups label sub-descriptors shall carry MCATagName (§5.3.6.5 Table 7). | Audio | 5.3.6.5✓ error | 5.3.6.5✓ error | 5.3.6.5✓ error |
| `ST2067-2/GroupOfSoundfieldGroupsMissingMCATitle` | GroupOfSoundfieldGroupsLabelSubDescriptor shall carry MCATitle (§5.3.6.5 Table 7). | Audio | 5.3.6.5✓ error | 5.3.6.5✓ error | 5.3.6.5✓ error |
| `ST2067-2/GroupOfSoundfieldGroupsMissingMCATitleVersion` | GroupOfSoundfieldGroupsLabelSubDescriptor shall carry MCATitleVersion (§5.3.6.5 Table 7). | Audio | 5.3.6.5✓ error | 5.3.6.5✓ error | 5.3.6.5✓ error |
| `ST2067-2/GroupOfSoundfieldGroupsMissingMCAAudioContentKind` | GroupOfSoundfieldGroupsLabelSubDescriptor shall carry MCAAudioContentKind (§5.3.6.5 Table 7). | Audio | 5.3.6.5✓ error | 5.3.6.5✓ error | 5.3.6.5✓ error |
| `ST2067-2/GroupOfSoundfieldGroupsMissingMCAAudioElementKind` | GroupOfSoundfieldGroupsLabelSubDescriptor shall carry MCAAudioElementKind (§5.3.6.5 Table 7). | Audio | 5.3.6.5✓ error | 5.3.6.5✓ error | 5.3.6.5✓ error |
| `ST2067-2/AudioEssenceNotHomogeneous` | Within a Composition, the audio Quantization and Sampling Rate (Table 11) shall remain constant across the Audio Track Files (§6.2.1). | Audio | 6.2.1✓ error | 6.2.1✓ error | 6.2.1✓ error |
| `ST2067-2/AudioVirtualTrackLabelsDiffer` | All Audio Track Files referenced by one Virtual Track shall have identical sets of GroupOfSoundfieldGroups, SoundfieldGroup and AudioChannel label sub-descriptors (§6.3.2). | Audio | 6.3.2✓ error | 6.3.2✓ error | 6.3.2✓ error |
| `ST2067-2/TimedTextUCSEncodingNotUTF8` | TimedTextDescriptor UCSEncoding must be UTF-8. | Subtitle | 5.4.2✓ error | 4.3✓ error | 4.3✓ error |
| `ST2067-2/TimedTextNamespaceNotIMSC` | TimedTextDescriptor NamespaceURI must be one of the IMSC1 profile namespaces. | Subtitle | —✓ | 5.4.2✓ error | 5.4.2✓ error |
| `ST2067-2/TimedTextResourceMIMETypeUnsupported` | DCTimedTextResourceSubDescriptor MIMEType must be image/png (image resources) or application/x-font-opentype (font resources); ST 2067-2:2020 also allows font/otf. | Subtitle | 5.4.5✓ error | 5.4.5✓ error | 5.4.5✓ error |
| `ST2067-2/TimedTextMappingKindNot0x13` | Timed-text Essence Container UL Mapping Kind byte (byte 14) must be 13h, Timed Text (ST 429-5 Annex A Table A.1). | Container | 5.4.2✓ error | 5.4.2✓ error | 5.4.2✓ error |
| `ST2067-2/TimedTextDataEssenceCodingPresent` | The DataEssenceCoding items shall not be present in a Timed Text Track File. | Subtitle | —✓ | —✓ | 5.4.1✓ error |
| `ST2067-2/TopLevelFilePackageOriginNotZero` | The Origin Property of all Track items in the Top-Level File Package shall be zero. | Container | —✓ | 5.1.7✓ error | 5.1.7✓ error |
| `ST2067-2/TopLevelFilePackageFiller` | The Structural Components item of the Top-Level File Package shall not reference any Filler component, i.e. the Essence Element of the Essence Container is not empty. | Container | —✓ | 5.1.8✓ error | 5.1.8✓ error |
| `ST2067-2/MainImageVirtualTrackCount` | A Composition shall contain exactly one Main Image Virtual Track. | Structure | 6.3.1✓ error | 6.3.1✓ error | 6.3.1✓ error |
| `ST2067-2/AudioVirtualTrackMissing` | A Composition shall contain one or more Audio Virtual Tracks (ST 2067-2:2013 and 2016; 2020 allows zero). | Structure | 6.3.2✓ error | 6.3.2✓ error | —✓ |
| `ST2067-2/TrackFileMediaType` | The Packing List Type of a Track File is not application/mxf (§5.1.6). | Asset | 5.1.6✓ error | 5.1.6✓ error | 5.1.6✓ error |
| `ST2067-2/CompositionEditRateMismatch` | The Composition Edit Rate shall be equal to the edit rate of the image essence referenced by the Main Image Virtual Track (§6.4). | Timing | 6.4✓ error | 6.4✓ error | 6.4✓ error |
| `ST2067-2/MainImageEditRateMismatch` | The Edit Rate of the Main Image Resource elements shall be equal to the image frame rate of the underlying essence (2013, 2016) / the Sample Rate item of its Generic Picture Essence Descriptor (2020) (§6.3.1). | Timing | 6.3.1✓ error | 6.3.1✓ error | 6.3.1✓ error |
| `ST2067-2/AudioEditRateMismatch` | The Edit Rate of the MainAudioSequence Resource elements shall be equal to the audio sampling rate of the underlying essence (§6.3.2). | Timing | 6.3.2✓ error | 6.3.2✓ error | 6.3.2✓ error |
| `ST2067-2/ContentVersionMissing` | A Composition Playlist instance shall contain at least one ContentVersion element (ST 2067-2:2013 and 2016 §6.7; dropped in 2020). | Structure | 6.7✓ error | 6.7✓ error | —✓ |
| `ST2067-2/ReferenceImageEditRateMissing` | The Reference Image Edit Rate item of the sound essence descriptor is absent: it shall be present (2013) / should be present (2016, 2020) (§5.3.5 Table 6). | Audio | 5.3.5✓ error | 5.3.5✓ warning | 5.3.5✓ warning |
| `ST2067-2/ReferenceImageEditRateMismatch` | The Reference Image Edit Rate of the sound essence descriptor shall be equal to the Composition Edit Rate (ST 2067-2:2013 §5.3.5 Table 6; 2016 and 2020 drop the equality). | Audio | 5.3.5✓ error | —✓ | —✓ |
| `ST2067-2/AssetIdPackageUidMismatch` | The Packing List Asset Id of a Track File shall be the Package UID value (2013 §7.2 Table 18) / the material number of the Package UID value (2016, 2020 §7.3.1 Table 19) of its Top-level File Package. | Reference | 7.2✓ error | 7.3.1✓ error | 7.3.1✓ error |
| `ST2067-2/TrackFileIdPackageUidMismatch` | The UUID value of the TrackFileId element shall be equal to the material number part of the Package UID of the Top-level File Package of the Track File (§6.5). | Reference | 6.5✓ error | 6.5✓ error | 6.5✓ error |
| `ST2067-2/PackageUidForm` | The Package UID of a Track File shall be a basic UMID with a UUID material number, whose first 16 bytes are 060a2b34.01010105.01010f20.13000000 (byte 11 0Fh, byte 12 20h, instance number 0) (§5.1.5). | Container | 5.1.5✓ error | 5.1.5✓ error | 5.1.5✓ error |
| `ST2067-2/UuidNotVersion4` | UUID values that identify assets or cryptographic information shall be generated from a (pseudo-)random number source and have a Version field value of 4 (§4.2). | Reference | 4.2✓ error | 4.2✓ error | 4.2✓ error |
| `ST2067-2/UuidNotRfc4122` | UUID values used by this specification shall be generated as specified in IETF RFC 4122 (§4.2): the variant field is 10xx and the version field is 1 to 5. | Reference | 4.2✓ error | 4.2✓ error | 4.2✓ error |
| `ST2067-2/AssetIdNotType5` | For assets not listed in Table 19, the Packing List Asset Id shall be a Type 5 UUID made from the SHA-1 hash of the entire asset (§7.3.1). | Reference | —✓ | 7.3.1✓ error | 7.3.1✓ error |
| `ST2067-2/SampleRateNotAudioSampleRate` | The Sample Rate item of the Wave Audio Essence Descriptor shall be the same as its Audio Sampling Rate (ST 2067-2:2020 §5.3.4.1 Table 4). | Audio | —✓ | —✓ | 5.3.4.1✓ error |
| `ST2067-2/ReferenceAudioAlignmentLevelMissing` | The Reference Audio Alignment Level item of the sound essence descriptor should be present (§5.3.5 Table 6). | Audio | 5.3.5✓ warning | 5.3.5✓ warning | 5.3.5✓ warning |
| `ST2067-2/GroupOfSoundfieldGroupsLabelCount` | An Audio Track File shall contain zero or one GroupOfSoundfieldGroupsLabelSubDescriptor (§5.3.6.4). | Audio | 5.3.6.4✓ error | 5.3.6.4✓ error | 5.3.6.4✓ error |
| `ST2067-2/MCAChannelIDConflict` | Each audio channel shall be associated with exactly one AudioChannelLabelSubDescriptor, and each AudioChannelLabelSubDescriptor with exactly one audio channel (§5.3.6.2). | Audio | 5.3.6.2✓ error | 5.3.6.2✓ error | 5.3.6.2✓ error |
| `ST2067-2/SegmentShorterThanOneFrame` | The duration of a Segment shall be greater than or equal to the duration of one image essence frame referenced by the Main Image Virtual Track (§6.6). | Timing | 6.6✓ error | 6.6✓ error | 6.6✓ error |
| `ST2067-2/MainMarkerVirtualTrackCount` | A Composition shall contain zero or one Main Marker Virtual Track (§6.3.6). | Structure | —✓ | 6.3.6✓ error | 6.3.6✓ error |
| `ST2067-2/CDPParentTrackIdNotTimedText` | The ParentTrackId shall contain the TrackId of the Data Essence (2016) / Timed Text (2020) Virtual Track associated with the CDP Virtual Track (§6.3.5). | Reference | —✓ | 6.3.5✓ error | 6.3.5✓ error |
| `ST2067-2/CDPVirtualTrackCount` | For each Data Essence (2016) / Timed Text (2020) Virtual Track that contains HearingImpairedCaptionsSequence elements, a Composition shall contain zero or one CDP Virtual Track (§6.3.5). | Structure | —✓ | 6.3.5✓ error | 6.3.5✓ error |
| `ST2067-2/AncillaryDataContainerLabel` | An Ancillary Data Track File shall conform to SMPTE ST 436-1 (§5.5). | Data | 5.5✓ error | 5.5✓ error | 5.5✓ error |
| `ST2067-2/AncillaryResourceNotAncillaryTrackFile` | All AncillaryDataSequence elements shall contain Resource elements of type TrackFileResourceType that reference Track Files that conform to Section 5.5 (§6.3.4). | Reference | 6.3.4✓ error | 6.3.4✓ error | 6.3.4✓ error |
| `ST2067-2/CDPResourceNotAncillaryTrackFile` | All CDPSequence elements shall contain Resource elements of type TrackFileResourceType that reference a CDP Track File that conforms to Section 5.6 (§6.3.5). | Reference | —✓ | 6.3.5✓ error | 6.3.5✓ error |
| `ST2067-2/TimedTextResourceNotTrackFile` | Each Resource within a Data Essence (2013, 2016) / Timed Text (2020) Virtual Track shall be of type TrackFileResourceType (§6.3.3). | Subtitle | 6.3.3✓ error | 6.3.3✓ error | 6.3.3✓ error |
| `ST2067-2/StereoResourceTiming` | A StereoImageTrackFileResourceType and its LeftEye and RightEye elements shall have the same SourceDuration (2013) / the same SourceDuration and EditRate, with a RepeatCount of 1 on each eye (2016 Annex D, 2020 Annex C). | Timing | D✓ error | D✓ error | C✓ error |
| `ST2067-2/StereoEyesSameTrackFile` | A StereoImageTrackFileResourceType shall represent stereoscopic content consisting of two Track Files, each of monoscopic essence (2013, 2016 Annex D; 2020 Annex C). | Reference | D✓ error | D✓ error | C✓ error |
| `ST2067-2/PackingListGroupIdPresent` | The GroupId element should not be present in the Packing List (2016, 2020 §7.3.3). | Structure | —✓ | 7.3.3✓ warning | 7.3.3✓ warning |
| `ST2067-2/FontMediaTypeLegacy` | The media type application/x-font-opentype should not be used, unless compatibility with earlier versions of ST 2067-2 is desired (2020 §5.4.6). | Subtitle | —✓ | —✓ | 5.4.6✓ info |
| `ST2067-2/ActiveAreaOutsideDisplay` | The Active Rectangle Width and Height values shall be no greater than the Display Width and Display Height, taking into account any Active X Offset and Active Y Offset (2013, 2016 Annex H; 2020 Annex G). | Video | H✓ error | H✓ error | G✓ error |
| `ST2067-2/ActiveAreaOffsetNegative` | The Active X Offset and Active Y Offset values shall not be negative (2013, 2016 Annex H; 2020 Annex G). | Video | H✓ error | H✓ error | G✓ error |
| `ST2067-2/FrameIntegrityCipherAlgorithm` | When an Image Track File conforms to ST 429-6 to enable frame integrity checks, the Cipher Algorithm ID shall be 'no cipher algorithm used' (all zero) (2016, 2020 §5.2.4). | Security | —✓ | 5.2.4✓ error | 5.2.4✓ error |
| `ST2067-2/FrameIntegrityMicAlgorithm` | When an Image Track File conforms to ST 429-6 to enable frame integrity checks, the MIC Algorithm ID shall be 060e2b34.04010107.02090202.01000000 (HMAC-SHA1 with 128-bit key) (2016, 2020 §5.2.4). | Security | —✓ | 5.2.4✓ error | 5.2.4✓ error |
| `ST2067-2/FrameIntegrityKeyId` | When an Image Track File conforms to ST 429-6 to enable frame integrity checks, the Cryptographic Key ID shall be 42b5ea14-233d-415c-b7d8-8b2dbd95ad39 (2016, 2020 §5.2.4). | Security | —✓ | 5.2.4✓ error | 5.2.4✓ error |
| `ST2067-2/BodyPartitionSpacing` | With the exception of the last body partition, the body partitions of a frame-wrapped Track File shall occur every 60 ± 6 s (§5.1.3). | Container | 5.1.3✓ error | 5.1.3✓ error | 5.1.3✓ error |
| `ST2067-2/IndexPartitionNotFollowing` | At each partition point in a Track File, the index partition shall follow the essence partition that it indexes (§5.1.4). | Container | 5.1.4✓ error | 5.1.4✓ error | 5.1.4✓ error |
| `ST2067-2/XmlDocumentNotUtf8` | XML documents shall use UTF-8 encoding (§4.3). | Structure | 4.3✓ error | 4.3✓ error | 4.3✓ error |
| `ST2067-2/TimedTextResourceIdMissing` | The metadata element of the head element of the timed text document shall contain a single instance of the TimedTextResourceID element (2013 §5.4.3). | Subtitle | 5.4.3✓ error | —✓ | —✓ |
| `ST2067-2/TimedTextResourceIdMismatch` | The UUID value of the TimedTextResourceID element shall equal the UUID value of the Resource ID item of the Timed Text Descriptor (§5.4.3). | Subtitle | 5.4.3✓ error | 5.4.3✓ error | 5.4.3✓ error |
| `ST2067-2/TimedTextRootLanguage` | If the data essence is associated with a single primary language, the xml:lang attribute of the root <tt> element shall identify the primary language (§5.4.3). | Subtitle | 5.4.3✓ error | 5.4.3✓ error | 5.4.3✓ error |
| `ST2067-2/TimedTextImageResourceMissing` | For each distinct image URI referenced, an image resource shall be carried as an Ancillary Resource in the same Track File, with MIME type image/png and an AncillaryResourceID that is the Type 5 UUID of the URI (NameSpace_URL, SHA-1) (§5.4.5). | Subtitle | 5.4.5✓ error | 5.4.5✓ error | 5.4.5✓ error |
| `ST2067-2/TimedTextFontResourceMissing` | For each distinct font family that is referenced and not a generic font family, a font resource shall be carried as an Ancillary Resource in the same Track File, with MIME type application/x-font-opentype (2013, 2016) / font/otf or application/x-font-opentype (2020) and an AncillaryResourceID that is the Type 5 UUID of the family name (Name Space ID b6cc57a0-87e7-4e75-b1c3-3359f3ae8817) (§5.4.6). | Subtitle | 5.4.6✓ error | 5.4.6✓ error | 5.4.6✓ error |
| `ST2067-2/TimedTextImageUriDuplicate` | No two image resources referenced in a single Track File shall have identical URI (2013, 2016 §5.4.5). | Subtitle | 5.4.5✓ error | 5.4.5✓ error | —✓ |
| `ST2067-2/AssetIdDocumentIdMismatch` | The Packing List Id of an Output Profile List (2016, 2020) or a Sidecar Composition Map (2020) shall be the Id element of that document (§7.3.1 Table 19). | Reference | —✓ | 7.3.1✓ error | 7.3.1✓ error |
| `ST2067-2/MainImageResourceNotImageTrackFile` | If the image essence is monoscopic, all MainImageSequence elements shall contain Resource elements of type TrackFileResourceType that reference a Track File that conforms to Section 5.2 (§6.3.1): the Track File a Resource references carries sound or data essence, not image essence. | Reference | 6.3.1✓ error | 6.3.1✓ error | 6.3.1✓ error |
| `ST2067-2/AudioResourceNotAudioTrackFile` | Each MainAudioSequence element shall contain Resource elements of type TrackFileResourceType that reference an Audio Track File conforming to Section 5.3 (§6.3.2): the Track File a Resource references carries image or data essence, not sound essence. | Reference | 6.3.2✓ error | 6.3.2✓ error | 6.3.2✓ error |
| `ST2067-2/TimedTextResourceNotTimedTextTrackFile` | Each Resource within a Data Essence (2013, 2016) / Timed Text (2020) Virtual Track shall reference a Track File that conforms to Section 5.4 (§6.3.3): the Track File a Resource references carries no Timed Text Descriptor. | Subtitle | 6.3.3✓ error | 6.3.3✓ error | 6.3.3✓ error |
| `ST2067-2/TimedTextResourceDurationShort` | Each Resource within a Data Essence (2013, 2016) / Timed Text (2020) Virtual Track shall have a native duration equal to or larger than the time coordinate after which no element will be active in the timeline of the underlying Track File (§6.3.3): an element of the timed text document is active after the IntrinsicDuration of the Resource. | Subtitle | 6.3.3✓ error | 6.3.3✓ error | 6.3.3✓ error |
| `ST2067-2/FrameIntegrityMicMissing` | When an Image Track File conforms to ST 429-6 to enable frame integrity checks, the MIC item shall be present (2016, 2020 §5.2.4): an encrypted triplet ends before its MIC item, or the MIC is empty. | Security | —✓ | 5.2.4✓ error | 5.2.4✓ error |
| `ST2067-2/FrameIntegrityPlaintextOffset` | When an Image Track File conforms to ST 429-6 to enable frame integrity checks, Plaintext Offset shall be equal to Source Length (2016, 2020 §5.2.4): the whole frame is left in plaintext. | Security | —✓ | 5.2.4✓ error | 5.2.4✓ error |
| `ST2067-2/EssenceDescriptorSampleRateMissing` | An EssenceDescriptor lacks SampleRate: the entire File Descriptor structure of each referenced Track File shall be mapped to its EssenceDescriptor (§6.8), and Sample Rate is a Required File Descriptor item (ST 377-1). | Data | 6.8✓ error | 6.8✓ error | 6.8✓ error |
| `ST2067-2/WaveBlockAlign` | The Block Align of the Wave Audio Essence Descriptor is not Channel Count × floor((Quantization Bits + 7) / 8), as ST 382 §7.2 gives it for uncompressed PCM (§5.3.4.1). | Audio | 5.3.4.1✓ error | 5.3.4.1✓ error | 5.3.4.1✓ error |
| `ST2067-2/WaveAverageBytesPerSecond` | The Average Bytes Per Second of the Wave Audio Essence Descriptor is not the data rate of its uncompressed PCM audio, Audio Sampling Rate × Block Align (§5.3.4.1, ST 382 §7.2). | Audio | 5.3.4.1✓ error | 5.3.4.1✓ error | 5.3.4.1✓ error |
| `ST2067-2/WaveClipLengthNotEightBytes` | The length field of a clip-wrapped Wave audio element is not 8 bytes, BER long form (87h followed by 7 bytes), as ST 382 §6.5.5 requires (§5.3.3). | Container | 5.3.3✓ error | 5.3.3✓ error | 5.3.3✓ error |
| `ST2067-2/SoundEssenceCodingNotPcm` | The Sound Essence Coding of the Wave Audio Essence Descriptor names a coding other than uncompressed PCM packed as AES31-2 (§5.3.3, ST 382 §7.2.1). | Audio | 5.3.3✓ error | 5.3.3✓ error | 5.3.3✓ error |
| `ST2067-2/SoundEssenceCodingPresent` | The Wave Audio Essence Descriptor of uncompressed PCM audio carries a Sound Essence Coding item, which ST 382 §7.2.1 says should be absent (§5.3.3). | Audio | 5.3.3✓ warning | 5.3.3✓ warning | 5.3.3✓ warning |
| `ST2067-2/MCALabelNotPerTable8` | An MCA label whose UL is an ST 2067-8 label has a UL that ST 2067-8 does not list, or an MCA Tag Symbol or MCA Tag Name other than ST 2067-8 gives it (§5.3.6.6 Table 8). | Audio | 5.3.6.6✓ error | 5.3.6.6✓ error | 5.3.6.6✓ error |
| `ST2067-2/SoundfieldGroupChannelNotMember` | A channel label references a soundfield group label whose soundfield group does not contain that channel, as ST 2067-8 Table 3 lists them (§5.3.6.6). | Audio | 5.3.6.6✓ error | 5.3.6.6✓ error | 5.3.6.6✓ error |
| `ST2067-2/FrameIntegrityCipherKey` | The MIC of a frame of an Image Track File that uses ST 429-6 for frame integrity does not verify with the fixed Cipher Key 0xcdea9b5a9bf00a0d564dd5ff0c19757d: another key was used, or the frame is damaged (2016, 2020 §5.2.4). | Security | —✓ | 5.2.4✓ error | 5.2.4✓ error |
| `ST2067-2/TimedTextImscProhibitedParameter` | The timed text document uses a parameter the IMSC profiles prohibit: ttp:clockMode, ttp:dropMode, ttp:markerMode, ttp:pixelAspectRatio, ttp:subFrameRate or a ttp:timeBase other than media (2016, 2020 §5.4.2). | Subtitle | —✓ | 5.4.2✓ error | 5.4.2✓ error |
| `ST2067-2/TimedTextImscParameterMissing` | The timed text document uses frames, ticks or pixel lengths without ttp:frameRate, ttp:tickRate or tts:extent on its tt element, as IMSC requires (2016, 2020 §5.4.2). | Subtitle | —✓ | 5.4.2✓ error | 5.4.2✓ error |
| `ST2067-2/TimedTextImscImageProfileText` | The Timed Text Descriptor names an IMSC Image Profile, but the document holds p, span or br elements, which that profile prohibits (2016, 2020 §5.4.2). | Subtitle | —✓ | 5.4.2✓ error | 5.4.2✓ error |

## SMPTE ST 2067-3 — Composition Playlist

| Rule | Description | Category | 2013 | 2016 | 2020 |
|------|-------------|----------|------|------|------|
| `ST2067-3/SignatureDigestMismatch` | The digest of the CPL, without its Signature, differs from the DigestValue of the Signature: the CPL was changed after it was signed, so the signature does not apply to the entire CPL (§6.1.18). | Security | 6.1.18✓ error | 6.1.18✓ error | 6.1.18✓ error |
| `ST2067-3/SignatureValueInvalid` | The SignatureValue of the CPL does not verify with the key of the signer's certificate: the signature does not authenticate the CPL (§6.1.18). | Security | 6.1.18✓ error | 6.1.18✓ error | 6.1.18✓ error |
| `ST2067-3/SignerNotSigningCertificate` | The Signer of the CPL does not identify the entity that signed it: its X509IssuerSerial names no certificate of KeyInfo, or one whose key does not verify the signature (§6.1.17). | Security | 6.1.17✓ error | 6.1.17✓ error | 6.1.17✓ error |
| `ST2067-3/ContentTitleEmpty` | ContentTitle is empty; it shall contain a human-readable title. | Metadata | 6.1.7✓ error | 6.1.7✓ error | 6.1.7✓ error |
| `ST2067-3/ResourceListEmpty` | A Sequence has an empty ResourceList; the SequenceType schema requires one or more Resource elements. | Structure | 6.10✓ error | 6.10✓ error | 6.10✓ error |
| `ST2067-3/ContentKindUnknown` | ContentKind uses an unrecognized value under the SMPTE scope. | Metadata | 6.1.8✓ error | 6.1.8✓ error | 6.1.8✓ error |
| `ST2067-3/SourceEncodingNoEssenceDescriptorList` | SourceEncoding present but EssenceDescriptorList absent. | Reference | 6.12.1✓ error | 6.12.1✓ error | 6.12.1✓ error |
| `ST2067-3/SourceEncodingUnresolved` | SourceEncoding does not match any EssenceDescriptor Id. | Reference | 6.12.1✓ error | 6.12.1✓ error | 6.12.1✓ error |
| `ST2067-3/EssenceDescriptorListEmpty` | EssenceDescriptorList present but contains no descriptors. | Structure | 6.1✓ error | 6.1✓ error | 6.1✓ error |
| `ST2067-3/ContentVersionListEmpty` | ContentVersionList present but empty. | Structure | 6.1✓ error | 6.1✓ error | 6.1✓ error |
| `ST2067-3/ContentVersionIdInvalid` | ContentVersion/Id is empty (shall be a URI). | Metadata | 6.8.1✓ error | 6.8.1✓ error | 6.8.1✓ error |
| `ST2067-3/ContentVersionLabelTextMissing` | ContentVersion/LabelText is absent. | Metadata | 6.8✓ error | 6.8✓ error | 6.8✓ error |
| `ST2067-3/LocaleLanguageTagInvalid` | Locale language tag does not conform to RFC 5646. | Metadata | 6.5.2✓ error | 6.5.2✓ error | 6.5.2✓ error |
| `ST2067-3/TrackIdNotUnique` | TrackId is not unique within a segment. | Structure | 6.9.3✓ error | 6.9.3✓ error | 6.9.3✓ error |
| `ST2067-3/MarkerOffsetOutOfRange` | Marker offset exceeds the resource IntrinsicDuration. | Timing | 6.13✓ error | 6.13✓ error | 6.13✓ error |
| `ST2067-3/MarkerLabelUnknown` | Marker label is not a recognized SMPTE standard value. | Metadata | 6.14.2✓ error | 6.14.1.2✓ error | 6.14.1.2✓ error |
| `ST2067-3/SegmentDuration` | All virtual tracks in a segment must span the same number of edit units. | Timing | 7.2✓ error | 7.2✓ error | 7.2✓ error |
| `ST2067-3/ContentVersionIdDuplicate` | No two ContentVersion elements shall have identical Id values. | Structure | 6.1.9✓ error | 6.1.9✓ error | 6.1.9✓ error |
| `ST2067-3/SegmentDurationIntegerEditUnits` | Sequence duration shall be an integer number of Composition Edit Units. | Timing | 7.3✓ error | 7.3✓ error | 7.3✓ error |
| `ST2067-3/UniqueSegmentId` | Duplicate Segment Id within the CPL. | Structure | 6.9.1✓ error | 6.9.1✓ error | 6.9.1✓ error |
| `ST2067-3/UniqueEssenceDescriptorId` | Duplicate EssenceDescriptor Id within the CPL. | Structure | 6.7.1✓ error | 6.7.1✓ error | 6.7.1✓ error |
| `ST2067-3/UniqueResourceId` | Duplicate Resource Id within the CPL. | Structure | 6.11.1✓ error | 6.11.1✓ error | 6.11.1✓ error |
| `ST2067-3/EntryPoint` | EntryPoint exceeds IntrinsicDuration, leaving no valid SourceDuration. | Timing | 6.11.6✓ error | 6.11.6✓ error | 6.11.6✓ error |
| `ST2067-3/ResourceDuration` | EntryPoint + SourceDuration exceeds IntrinsicDuration. | Timing | 6.11.6✓ error | 6.11.6✓ error | 6.11.6✓ error |
| `ST2067-3/RepeatCount` | RepeatCount shall be a positive integer. | Timing | 6.11✓ error | 6.11✓ error | 6.11✓ error |
| `ST2067-3/TrackFileId` | A non-marker resource is missing a TrackFileId. | Reference | 6.12✓ error | 6.12✓ error | 6.12✓ error |
| `ST2067-3/SourceEncodingMissing` | A non-marker resource is missing its SourceEncoding (a required element of TrackFileResourceType). | Reference | 6.12✓ error | 6.12✓ error | 6.12✓ error |
| `ST2067-3/VirtualTrackContinuity` | A virtual track (MarkerSequence included) is missing from one or more segments. | Structure | 6.9.3✓ error | 6.9.3✓ error | 6.9.3✓ error |
| `ST2067-3/VirtualTrackSequenceKind` | Sequences with equal TrackId are of different kinds in different segments; they shall belong to one Virtual Track, of a single kind of essence. | Structure | 6.9.3✓ error | 6.9.3✓ error | 6.9.3✓ error |
| `ST2067-3/ExtensionSequenceNotSequenceType` | An element in SequenceList is not a Sequence derived from SequenceType: in the CPL namespace, its Id or TrackId (UUIDType) is missing or malformed, its ResourceList is missing or has no Resource, or a Resource lacks a UUIDType Id or a non-negative integer IntrinsicDuration. | Structure | 6.9.3✓ error | 6.9.3✓ error | 6.9.3✓ error |
| `ST2067-3/ResourceTypeMixed` | The Resource elements of a Sequence are not all of the same type. | Structure | 6.10✓ error | 6.10✓ error | 6.10✓ error |
| `ST2067-3/MarkerSequenceResourceType` | A MarkerSequence holds a Resource that is not an instance of MarkerResourceType. | Structure | 6.9.3.1✓ error | 6.9.3.1✓ error | 6.9.3.1✓ error |
| `ST2067-3/DanglingEssenceDescriptor` | EssenceDescriptor present in EssenceDescriptorList but not referenced by any Resource. | Reference | 6.1.10.1✓ error | 6.1.10.1✓ error | 6.1.10.1✓ error |
| `ST2067-3/CplMediaType` | The Packing List Type of a Composition Playlist is not text/xml (§5.3). | Structure | 5.3✓ error | 5.3✓ error | 5.3✓ error |
| `ST2067-3/UniqueSequenceId` | Two Sequences share an Id; the Id shall uniquely identify the Sequence. | Structure | 6.10.1✓ error | 6.10.1✓ error | 6.10.1✓ error |
| `ST2067-3/ContentMaturityRatingAgencyDuplicate` | Two ContentMaturityRating elements of one ContentMaturityRatingList have the same Agency. | Metadata | 6.5.4✓ error | 6.5.4✓ error | 6.5.4✓ error |
| `ST2067-3/LocaleRegionInvalid` | Locale Region is not a region subtag (RFC 5646: 2ALPHA or 3DIGIT). | Metadata | 6.5.3✓ error | 6.5.3✓ error | 6.5.3✓ error |
| `ST2067-3/SignerWithoutSignature` | The CPL has a Signer element but no Signature element. | Reference | 6.1.17✓ error | 6.1.17✓ error | 6.1.17✓ error |
| `ST2067-3/SignatureWithoutSigner` | The CPL has a Signature element but no Signer element. | Reference | 6.1.18✓ error | 6.1.18✓ error | 6.1.18✓ error |
| `ST2067-3/HashAlgorithmMissing` | A Resource has a Hash element but no HashAlgorithm element. | Structure | —✓ | 6.12.4✓ warning | 6.12.5✓ error |
| `ST2067-3/HashAlgorithmWithoutHash` | A Resource has a HashAlgorithm element but no Hash element. | Structure | —✓ | — | 6.12.5✓ error |
| `ST2067-3/ResourceHashMismatch` | The Hash of a Resource does not match the digest of its track file. | Asset | — | 6.12.4✓ error | 6.12.4✓ error |
| `ST2067-3/ResourceHashLength` | The Hash of a Resource decodes to a digest that is neither 160 bits (20 bytes) nor 256 bits (32 bytes) long, so it is neither a SHA-256 digest nor a 160-bit result (§6.12.4). | Asset | 6.12.4✓ error | —✓ | —✓ |
| `ST2067-3/CplNotUtf8` | The CPL is not encoded in UTF-8: its bytes are not UTF-8 text, or its XML declaration names another encoding (§5.2). | Structure | 5.2✓ error | 5.2✓ error | 5.2✓ error |
| `ST2067-3/SignerX509Data` | X.509 certificates are used, but the Signer of the CPL does not hold exactly one X509Data element with exactly one X509IssuerSerial element (§6.1.17). | Structure | 6.1.17✓ error | 6.1.17✓ error | 6.1.17✓ error |
| `ST2067-3/TimecodeRateMismatch` | TimecodeRate is not the nearest integer to the Composition Edit Rate, the frame rate the canonical synthetic timecode of Clause 8 counts (§6.2.1.2, Clause 8). | Timing | 6.2.1.2✓ warning | 6.2.1.2✓ warning | 6.2.1.2✓ warning |
| `ST2067-3/TimecodeStartAddressOutOfRange` | The hours field of TimecodeStartAddress is above 23, or its frames field is not below the number of frame counts per second of the timecode: the starting value of the canonical synthetic timecode, an ST 12-1 timecode, is out of range (Clause 8). | Timing | 8✓ error | 8✓ error | 8✓ error |
| `ST2067-3/KeyIdMissing` | The header of a Track File lists the encrypted essence container (MXF-GC Frame-wrapped Encrypted Data), but a Resource that uses it has no KeyId (§6.12.3). | Reference | 6.12.3✓ error | 6.12.3✓ error | 6.12.3✓ error |
| `ST2067-3/CompositionEditRateZero` | The Composition Edit Rate is zero: a Composition Edit Unit lasts 1 / Composition Edit Rate (§6.1.12), and zero has no inverse. | Timing | 6.1.12✓ error | 6.1.12✓ error | 6.1.12✓ error |
| `ST2067-3/ResourceEditRateZero` | The EditRate of a Resource is zero: a Resource Edit Unit lasts 1 / Resource Edit Rate (§6.11.3), and zero has no inverse. | Timing | 6.11.3✓ error | 6.11.3✓ error | 6.11.3✓ error |

## SMPTE ST 2067-5 — Essence Component

| Rule | Description | Category | 2013 | 2020 |
|------|-------------|----------|------|------|
| `ST2067-5/OperationalPatternQualifier` | Operational Pattern UL byte 15 qualifier bits 1-3 shall be 0 (internal essence, stream file, uni-track). | Container | 5.2.1✓ error | 5.2.1✓ error |
| `ST2067-5/KagSizeNotOne` | IMF Essence Components shall have a KAG size of 1, unless this requirement conflicts with the underlying essence container specification (§5.2.5). | Container | 5.2.5✓ error | 5.2.5✓ error |
| `ST2067-5/EssenceContainerLabelNotSingle` | IMF Essence Components shall each specify one essence container label that corresponds to the essence container used in the file (§5.2.2). | Container | 5.2.2✓ error | 5.2.2✓ error |
| `ST2067-5/RandomIndexPackMissing` | All IMF Essence Components, when closed and complete, shall contain a Random Index Pack (RIP) as per SMPTE ST 377-1 (§5.1.5). | Container | 5.1.5✓ error | 5.1.5✓ error |
| `ST2067-5/NotClosedComplete` | When the writing operation is finished, the header or footer shall be marked closed and complete (§5.3). | Container | 5.3✓ error | 5.3✓ error |
| `ST2067-5/EssenceContainerNotGenericContainer` | IMF Essence Component files shall use the MXF Generic Container to wrap essence (§5.1.2). | Container | 5.1.2✓ error | 5.1.2✓ error |
| `ST2067-5/EssenceTrackNotSingle` | Only one essence track shall exist in the file package (§5.1.3); the header metadata constraints add that the material package shall contain only a single essence track. | Container | 5.1.3✓ error | 5.1.3✓ error |
| `ST2067-5/PartitionMixedContent` | A partition in an IMF Essence Component shall only have one of header metadata, essence, index table or ST 410 generic stream (§5.1.5). | Container | 5.1.5✓ error | 5.1.5✓ error |
| `ST2067-5/ClipWrappedPartitions` | Clip wrapped files shall have a header partition, one body partition with an index table, one body partition with clip wrapped essence and a footer partition (§5.1.5, Figure 1). | Container | 5.1.5✓ error | 5.1.5✓ error |
| `ST2067-5/BodyPartitionsIrregular` | Body partitions in a frame wrapped file shall occur at regular temporal spacing; the variation shall be less than the smaller of 1 second or 10% of partition_spacing (§5.1.5). | Container | 5.1.5✓ error | 5.1.5✓ error |
| `ST2067-5/IndexTablesIncomplete` | An IMF Essence Component shall have distributed and complete index tables (§5.1.1 item 9). | Container | 5.1.1✓ error | 5.1.1✓ error |
| `ST2067-5/IndexTablesNotDistributed` | Frame wrapped, variable bit-rate essence shall have distributed index tables (§5.1.6). | Container | 5.1.6✓ error | 5.1.6✓ error |
| `ST2067-5/AudioIndexNotCalculated` | Constant bitrate audio files shall have a calculated index table (§5.1.8). | Audio | 5.1.8✓ error | 5.1.8✓ error |
| `ST2067-5/PictureNotFrameWrapped` | Picture files shall be frame wrapped with complete index tables (§5.1.7). | Video | 5.1.7✓ error | 5.1.7✓ error |
| `ST2067-5/SystemItemPresent` | The Generic Container system item may be present but should not be used by IMF Essence Components (§5.2.3). | Container | 5.2.3✓ warning | 5.2.3✓ warning |
| `ST2067-5/FooterNotClosedComplete` | The footer of an essence component file may contain a copy of the header metadata and, when present, it shall be marked closed and complete (§5.3). | Container | 5.3✓ error | 5.3✓ error |
| `ST2067-5/PrimaryPackageNotFilePackage` | An IMF Essence Component shall have its primary package identifier set to the identity of the top-level file package (§5.1.1 item 13). | Metadata | 5.1.1✓ error | 5.1.1✓ error |
| `ST2067-5/EssenceContainerDataStreamIds` | Essence Container Data: BodySID and IndexSID shall be present and shall be different (§5.3, header metadata constraints). | Container | 5.3✓ error | 5.3✓ error |
| `ST2067-5/TrackEditRate` | The Edit Rate of a track for frame wrapped material shall equal the rate of content packages in the essence; clip wrapped audio shall have the edit rate set to the audio sampling rate (§5.3, header metadata constraints). | Container | 5.3✓ error | 5.3✓ error |
| `ST2067-5/MultipleDescriptorNotAllowed` | A Multiple Descriptor shall be present only for component files that have VBI and ANC data present, otherwise it shall not be used (§5.3, header metadata constraints). | Container | 5.3✓ error | 5.3✓ error |
| `ST2067-5/LocatorPresent` | Network Locator and Text Locator should not be present in essence component files (§5.3, header metadata constraints). | Container | 5.3✓ warning | 5.3✓ warning |
| `ST2067-5/HeaderPartitionNotAtStart` | The header partition of an essence component file shall start at the first byte of the file, with no run-in (§5.3). | Container | 5.3✓ error | 5.3✓ error |
| `ST2067-5/FooterPartitionMissing` | All files shall have a footer partition unless the file is being written or the essence container specification forbids a footer (§5.3). | Container | 5.3✓ error | 5.3✓ error |
| `ST2067-5/InterleavedEssenceContainers` | IMF Essence Components shall not contain interleaved Generic Containers (§5.1.4). | Container | 5.1.4✓ error | 5.1.4✓ error |
| `ST2067-5/PcmAudioNotClipWrapped` | PCM audio files shall be clip-wrapped (§5.1.8). | Audio | 5.1.8✓ error | 5.1.8✓ error |
| `ST2067-5/WaveDescriptorMissing` | A Wave Audio Essence Descriptor shall be present for all uncompressed PCM audio component files (§5.3, header metadata constraints). | Audio | 5.3✓ error | 5.3✓ error |
| `ST2067-5/EssenceElementTypesMixed` | Only one type of essence element shall be present (i.e. data, audio, picture or compound) in the essence container (§5.1.3). | Container | 5.1.3✓ error | 5.1.3✓ error |
| `ST2067-5/IndexPartitionNotAdjacent` | At each partition point, the index partition shall either lead (precede) the essence partition that it indexes or follow it (§5.1.6, index_strategy_frame and index_strategy_clip). | Container | 5.1.6✓ error | 5.1.6✓ error |
| `ST2067-5/DurationNotAccurate` | Known duration values shall be accurately signaled; SourceClip durations use the same rule as Sequences (§5.3, header metadata constraints). | Container | 5.3✓ error | 5.3✓ error |
| `ST2067-5/DurationUnknown` | Unknown duration may be flagged as -1 in the header during writing; duration values shall be updated in footer (and optionally header) partitions when a file writing operation finishes (§5.3, header metadata constraints). | Container | 5.3✓ error | 5.3✓ error |
| `ST2067-5/MpegDescriptorItemMissing` | When present for MPEG video component files, the MPEG Descriptor shall include picture essence coding, display width and height, aspect ratio, constant B frames, MaxGOP, B picture count, bit rate, ProfileAndLevel and vertical subsampling (§5.3, header metadata constraints). | Video | 5.3✓ error | 5.3✓ error |
| `ST2067-5/VbiDescriptorMissing` | A VBI Data Descriptor shall be present for all VBI components (§5.3, header metadata constraints; ST 436). | Container | 5.3✓ error | 5.3✓ error |
| `ST2067-5/AncDescriptorMissing` | An ANC Data Descriptor shall be present for all ANC components (§5.3, header metadata constraints; ST 436). | Container | 5.3✓ error | 5.3✓ error |
| `ST2067-5/GenerationIdNotResolved` | All data sets shall include a generation ID that references an identification set within the same file (§5.3.1). | Metadata | 5.3.1✓ error | 5.3.1✓ error |
| `ST2067-5/StaticTrackMetadata` | Metadata may be present on a static track, but this is discouraged: static metadata should be placed on an event track with the duration of the file (§5.3, header metadata constraints). | Metadata | 5.3✓ warning | 5.3✓ warning |
| `ST2067-5/DescriptiveSchemeNotListed` | When present, private, application-defined metadata schemes, and extensions to SMPTE ST 380 DMS-1-based schemes, shall be identified in the preface (§5.4.1). | Metadata | 5.4.1✓ error | 5.4.1✓ error |
| `ST2067-5/AudioEssenceNotClipWrapped` | An IMF Essence Component shall be clip wrapped for audio essence, per the designated GC (§5.1.1 item 4). | Audio | 5.1.1✓ error | 5.1.1✓ error |
| `ST2067-5/DataNotClipOrFrameWrapped` | An IMF Essence Component shall be clip wrapped or frame wrapped for data essence, per the designated GC (§5.1.1 item 5). | Container | 5.1.1✓ error | 5.1.1✓ error |
| `ST2067-5/AudioIndexNotVariable` | Variable bitrate audio files shall have a variable bitrate (VBR) index table (§5.1.8). | Audio | 5.1.8✓ error | 5.1.8✓ error |
| `ST2067-5/GenerationIdMissing` | All data sets shall include a generation ID that references an identification set within the same file (§5.3.1). | Metadata | 5.3.1✓ warning | 5.3.1✓ warning |
| `ST2067-5/ContentStoragePackages` | The Content Storage shall hold 1 material package and 1 top-level file package (§5.3, header metadata constraints). | Metadata | 5.3✓ error | 5.3✓ error |
| `ST2067-5/EssenceContainerDataNotSingle` | The Essence Container Data shall be one single entry corresponding to the single Generic Container (§5.3, header metadata constraints). | Metadata | 5.3✓ error | 5.3✓ error |
| `ST2067-5/MaterialPackageSourceClipNotSingle` | The material package shall be compliant with OP1a (§5.3, header metadata constraints): a single item, so one Source Clip on its essence track. | Metadata | 5.3✓ error | 5.3✓ error |
| `ST2067-5/MaterialPackageDurationMismatch` | The material package shall be compliant with OP1a (§5.3, header metadata constraints): its single Source Clip has the same duration as the top-level file package. | Metadata | 5.3✓ error | 5.3✓ error |
| `ST2067-5/EssenceDescriptorMissing` | There shall be a single essence descriptor for the essence of the source package (§5.3, header metadata constraints). | Metadata | 5.3✓ error | 5.3✓ error |

## SMPTE ST 2067-9 — Sidecar Composition Map

| Rule | Description | Category | 2018 |
|------|-------------|----------|------|
| `ST2067-9/SignatureDigestMismatch` | The digest of the Sidecar Composition Map, without its Signature, differs from the DigestValue of the Signature: the SCM was changed after it was signed, so the signature does not apply to the entire SCM (§7.2.5). | Security | 7.2.5✓ error |
| `ST2067-9/SignatureValueInvalid` | The SignatureValue of the Sidecar Composition Map does not verify with the key of the signer's certificate (§7.2.5). | Security | 7.2.5✓ error |
| `ST2067-9/SignerNotSigningCertificate` | The Signer of the Sidecar Composition Map does not identify the certificate used to sign it: its X509IssuerSerial names no certificate of KeyInfo, or one whose key does not verify the signature (§7.2.4). | Security | 7.2.4✓ error |
| `ST2067-9/MalformedXml` | SidecarCompositionMap document is not well-formed XML (§6.1). | Reference | 6.1✓ critical |
| `ST2067-9/SidecarAssetReferencedByVirtualTrack` | A sidecar asset shall not be referenced by any Virtual Track of its associated Compositions (§5). | Reference | 5✓ error |
| `ST2067-9/DuplicateAssetId` | Duplicate SidecarAsset Id within SidecarAssetList (§7.2.3). | Reference | 7.2.3✓ error |
| `ST2067-9/SignerWithoutSignature` | Signer element is present but the required Signature element is absent (§7.2.4). | Reference | 7.2.4✓ error |
| `ST2067-9/SignatureWithoutSigner` | Signature element is present but the required Signer element is absent (§7.2.5). | Reference | 7.2.5✓ error |
| `ST2067-9/SidecarAssetNotFound` | SidecarAsset Id is not an asset of the Packing List of the IMP that carries the SCM (§8). | Reference | 8✓ error |
| `ST2067-9/CplNotFound` | CPLId in AssociatedCPLList does not reference a known CPL in this package (§7.3.1.1). | Reference | 7.3.1.1✓ warning |
| `ST2067-9/DuplicateCplId` | Duplicate CPLId within a single AssociatedCPLList (§7.3.1.1). | Reference | 7.3.1.1✓ error |

## SMPTE ST 2067-20 — Application #2

| Rule | Description | Category | 2013 | 2016 |
|------|-------------|----------|------|------|
| `ST2067-20/ApplicationIdentification` | ApplicationIdentification is required for Application #2 compositions. | Metadata | 7.1✓ error | 7.1✓ error |
| `ST2067-20/AppIdMismatch` | ApplicationIdentification does not include the Application #2 value of the edition. | Metadata | 7.1✓ warning | 7.1✓ warning |
| `ST2067-20/ImageCharacteristics` | The image frame fits no combination of characteristics of Table 2 (frame size, bit depth, structure, frame rate, sampling, quantization, colour components, colorimetry). | Video | 5.1.2✓ error | 5.1.2✓ error |
| `ST2067-20/TransferCharacteristic` | Transfer Characteristic is not ITU-R BT.709 (06.0E.2B.34.04.01.01.01.04.01.01.01.01.02.00.00), the value of COLOR.1, COLOR.2 and COLOR.3. | Video | 6.1.2.1.5✓ error | 6.1.2.1.5✓ error |
| `ST2067-20/CodingEquations` | Coding Equations are not ITU BT-601 (COLOR.1, COLOR.2) or ITU BT-709 (COLOR.3) as the Color Primaries require. | Video | 6.1.2.1.6✓ error | 6.1.2.1.6✓ error |
| `ST2067-20/ColorPrimaries` | Color Primaries are not SMPTE 170M (COLOR.2), ITU-R BT.470 PAL (COLOR.1) or ITU-R BT.709 (COLOR.3). | Video | 6.1.2.1.7✓ error | 6.1.2.1.7✓ error |
| `ST2067-20/J2KRequired` | Picture Essence Coding is not JPEG 2000; Image Track Files shall conform to SMPTE ST 422 (JPEG 2000 in MXF). | Encoding | 6.1.2✓ error | 6.1.2✓ error |
| `ST2067-20/PictureEssenceCoding` | Picture Essence Coding is the JPEG 2000 node label, which reflects no profile and level. | Encoding | 6.1.2.1.8✓ error | 6.1.2.1.8✓ error |
| `ST2067-20/FrameLayout` | Frame Layout is not 00h (FULL_FRAME, progressive) or 01h (SEPARATE_FIELDS, interlaced). | Video | 6.1.2.1.4✓ error | 6.1.2.1.4✓ error |
| `ST2067-20/StoredF2Offset` | StoredF2Offset is present; Table 7 says it shall not be. | Video | 6.1.2.1.1✓ error | 6.1.2.1.1✓ error |
| `ST2067-20/SampledWidth` | SampledWidth is present and differs from StoredWidth. | Video | 6.1.2.1.1✓ error | 6.1.2.1.1✓ error |
| `ST2067-20/SampledHeight` | SampledHeight is present and differs from StoredHeight. | Video | 6.1.2.1.1✓ error | 6.1.2.1.1✓ error |
| `ST2067-20/SampledXOffset` | SampledXOffset is present and not 0. | Video | 6.1.2.1.1✓ error | 6.1.2.1.1✓ error |
| `ST2067-20/SampledYOffset` | SampledYOffset is present and not 0. | Video | 6.1.2.1.1✓ error | 6.1.2.1.1✓ error |
| `ST2067-20/DisplayF2Offset` | DisplayF2Offset is absent; Table 7 says it shall be present. | Video | 6.1.2.1.1✓ error | 6.1.2.1.1✓ error |
| `ST2067-20/AlphaTransparency` | AlphaTransparency is present; Table 7 says it shall not be. | Video | 6.1.2.1.1✓ error | 6.1.2.1.1✓ error |
| `ST2067-20/ImageAlignmentOffset` | ImageAlignmentOffset is present; Table 7 says it shall not be. | Video | 6.1.2.1.1✓ error | 6.1.2.1.1✓ error |
| `ST2067-20/ImageStartOffset` | ImageStartOffset is present; Table 7 says it shall not be. | Video | 6.1.2.1.1✓ error | 6.1.2.1.1✓ error |
| `ST2067-20/ImageEndOffset` | ImageEndOffset is present; Table 7 says it shall not be. | Video | 6.1.2.1.1✓ error | 6.1.2.1.1✓ error |
| `ST2067-20/FieldDominance` | FieldDominance is absent for an interlaced image, or present for a progressive one. | Video | 6.1.2.1.1✓ error | 6.1.2.1.1✓ error |
| `ST2067-20/TransferCharacteristicMissing` | TransferCharacteristic is absent; Table 7 says it shall be present. | Video | 6.1.2.1.1✓ error | 6.1.2.1.1✓ error |
| `ST2067-20/ColorPrimariesMissing` | ColorPrimaries is absent; Table 7 says it shall be present. | Video | 6.1.2.1.1✓ error | 6.1.2.1.1✓ error |
| `ST2067-20/CodingEquationsMissing` | CodingEquations is absent from a Y'C'BC'R (CDCI) descriptor; Table 7 says it shall be present. | Video | 6.1.2.1.1✓ error | 6.1.2.1.1✓ error |
| `ST2067-20/RequiredPictureCompression` | PictureCompression (Picture Essence Coding) is absent; Table 7 says it shall be present. | Video | 6.1.2.1.1✓ error | 6.1.2.1.1✓ error |
| `ST2067-20/ComponentMaxRef` | ComponentMaxRef is absent from an RGBA descriptor. | Video | 6.1.2.2.1✓ error | 6.1.2.2.1✓ error |
| `ST2067-20/ComponentMinRef` | ComponentMinRef is absent from an RGBA descriptor. | Video | 6.1.2.2.1✓ error | 6.1.2.2.1✓ error |
| `ST2067-20/AlphaMaxRef` | AlphaMaxRef is present; Table 9 says it shall not be. | Video | 6.1.2.2.1✓ error | 6.1.2.2.1✓ error |
| `ST2067-20/AlphaMinRef` | AlphaMinRef is present; Table 9 says it shall not be. | Video | 6.1.2.2.1✓ error | 6.1.2.2.1✓ error |
| `ST2067-20/ScanningDirection` | ScanningDirection is absent or not 00h (left to right, top to bottom). | Video | 6.1.2.2.1✓ error | 6.1.2.2.1✓ error |
| `ST2067-20/Palette` | Palette is present; Table 9 says it shall not be. | Video | 6.1.2.2.1✓ error | 6.1.2.2.1✓ error |
| `ST2067-20/PaletteLayout` | PaletteLayout is present; Table 9 says it shall not be. | Video | 6.1.2.2.1✓ error | 6.1.2.2.1✓ error |
| `ST2067-20/ComponentRefValues` | ComponentMinRef / ComponentMaxRef are not a pair of Table 10 (QE.1 16/235, 64/940; QE.2 0/255, 0/1023). | Video | 6.1.2.2.2✓ error | 6.1.2.2.2✓ error |
| `ST2067-20/ComponentDepth` | ComponentDepth is absent from a CDCI descriptor. | Video | 6.1.2.3.1✓ error | 6.1.2.3.1✓ error |
| `ST2067-20/VerticalSubsampling` | VerticalSubsampling is not 1. | Video | 6.1.2.3.1✓ error | 6.1.2.3.1✓ error |
| `ST2067-20/ColorSiting` | ColorSiting is absent or not 0 (co-sited). | Video | 6.1.2.3.1✓ error | 6.1.2.3.1✓ error |
| `ST2067-20/ReversedByteOrder` | ReversedByteOrder is present; Table 11 says it shall not be. | Video | 6.1.2.3.1✓ error | 6.1.2.3.1✓ error |
| `ST2067-20/PaddingBits` | PaddingBits is present; Table 11 says it shall not be. | Video | 6.1.2.3.1✓ error | 6.1.2.3.1✓ error |
| `ST2067-20/AlphaSampleDepth` | AlphaSampleDepth is present; Table 11 says it shall not be. | Video | 6.1.2.3.1✓ error | 6.1.2.3.1✓ error |
| `ST2067-20/RefLevelMissing` | BlackRefLevel, WhiteRefLevel or ColorRange is absent from a CDCI descriptor. | Video | 6.1.2.3.1✓ error | 6.1.2.3.1✓ error |
| `ST2067-20/HorizontalSubsampling` | HorizontalSubsampling is absent or neither 1 (4:4:4) nor 2 (4:2:2). | Video | 6.1.2.3.2✓ error | 6.1.2.3.2✓ error |
| `ST2067-20/BlackRefLevel` | BlackRefLevel is not the Table 12 value for the pixel bit depth (16 at 8 bit, 64 at 10 bit). | Video | 6.1.2.3.3✓ error | 6.1.2.3.3✓ error |
| `ST2067-20/WhiteRefLevel` | WhiteRefLevel is not the Table 12 value for the pixel bit depth (235 at 8 bit, 940 at 10 bit). | Video | 6.1.2.3.3✓ error | 6.1.2.3.3✓ error |
| `ST2067-20/ColorRange` | ColorRange is not the Table 12 value for the pixel bit depth (225 at 8 bit, 897 at 10 bit). | Video | 6.1.2.3.3✓ error | 6.1.2.3.3✓ error |
| `ST2067-20/Jpeg2000SubDescriptor` | The image descriptor has no JPEG 2000 Picture Sub Descriptor. | Encoding | 6.1.2.4.1✓ warning | 6.1.2.4.1✓ warning |
| `ST2067-20/CodingStyle` | The JPEG 2000 Picture Sub Descriptor has no Coding Style (CodingStyleDefault). | Encoding | 6.1.2.4.1✓ error | 6.1.2.4.1✓ error |
| `ST2067-20/J2CLayout` | The JPEG 2000 Picture Sub Descriptor has no J2CLayout. | Encoding | 6.1.2.4.1✓ error | 6.1.2.4.1✓ error |
| `ST2067-20/J2CLayoutValue` | J2CLayout is not { 'R', x, 'G', x, 'B', x, 0, ... } (R'G'B') or { 'Y', x, 'U', x, 'V', x, 0, ... } (Y'C'BC'R), where x is the pixel bit depth. | Encoding | — | 6.1.2.4.2✓ error |
| `ST2067-20/HomogeneousImageEssence` | Image essence characteristics or the JPEG 2000 profile differ between the image descriptors of one composition. | Video | 7.2.1✓ error | 7.2.1✓ error |
| `ST2067-20/SegmentDurationMultiple` | Segment duration must be an integer multiple of 5 edit units when the audio samples per Composition Edit Unit are not an integer. | Timing | 7.4✓ error | 7.4✓ error |
| `ST2067-20/StoredSize` | StoredWidth or StoredHeight is not the image size the JPEG 2000 sub-descriptor gives (Xsiz - XOsiz, Ysiz - YOsiz): the frame size for progressive images, the field size for interlaced ones (Table 8). | Video | 6.1.2.1.2✓ error | 6.1.2.1.2✓ error |

## SMPTE ST 2067-21 — Application #2E

| Rule | Description | Category | 2014 | 2016 | 2020 | 2023 | 2026 |
|------|-------------|----------|------|------|------|------|------|
| `ST2067-21/ColorSystem` | Color system designator is not in the permitted set. | Video | 6.1✓ error | 6.1✓ error | 6.2✓ error | 6.2✓ error | 7.2✓ error |
| `ST2067-21/BlackRefLevel` | BlackRefLevel value is inconsistent with ComponentDepth. | Video | 6.1.4✓ error | 6.3✓ error | 6.4.3✓ error | 6.4.3✓ error | 7.4.3✓ error |
| `ST2067-21/WhiteRefLevel` | WhiteRefLevel value is inconsistent with ComponentDepth. | Video | 6.1.4✓ error | 6.3✓ error | 6.4.3✓ error | 6.4.3✓ error | 7.4.3✓ error |
| `ST2067-21/ColorRange` | ColorRange value is not in the permitted set. | Video | 6.1.4✓ error | 6.3✓ error | 6.4.3✓ error | 6.4.3✓ error | 7.4.3✓ error |
| `ST2067-21/ApplicationIdentification` | ApplicationIdentification is required for App2E compositions. | Metadata | 7✓ error | 7.1✓ error | 7.1✓ error | 7.1✓ error | 8.1✓ error |
| `ST2067-21/AppIdMismatch` | ApplicationIdentification in CPL ExtensionProperties does not include the expected App2E URI. | Metadata | 7✓ warning | 7.1✓ warning | 7.1✓ warning | 7.1✓ warning | 8.1✓ warning |
| `ST2067-21/ComponentRefValues` | Component max/min reference values are inconsistent with bit depth. | Video | —✓ | 6.2✓ error | 6.3.2✓ error | 6.3.2✓ error | 7.3.2✓ error |
| `ST2067-21/MaxCLLMaxFALL` | MaxCLL / MaxFALL HDR metadata is absent; recommended for HDR content. | Video | —✓ | 7.2✓ info | 7.5✓ info | 7.5✓ info | 8.3.3✓ info |
| `ST2067-21/FrameRate` | Frame rate is not in the permitted set for App2E. | Video | —✓ | —✓ | 5.2✓ error | 5.2✓ error | 6.2.1✓ error |
| `ST2067-21/Resolution` | Image resolution is not in the permitted set for App2E. | Video | —✓ | —✓ | 5.2✓ error | 5.2✓ error | 6.2.1✓ error |
| `ST2067-21/RequiredStoredWidth` | RGBA/CDCI descriptor is missing the required StoredWidth field. | Encoding | —✓ | —✓ | 6.1.1✓ error | 6.1.1✓ error | 7.1.2✓ error |
| `ST2067-21/RequiredStoredHeight` | RGBA/CDCI descriptor is missing the required StoredHeight field. | Encoding | —✓ | —✓ | 6.1.1✓ error | 6.1.1✓ error | 7.1.2✓ error |
| `ST2067-21/RequiredSampleRate` | RGBA/CDCI descriptor is missing the required SampleRate field. | Encoding | —✓ | —✓ | 6.1.1✓ error | 6.1.1✓ error | 7.1.2✓ error |
| `ST2067-21/RequiredFrameLayout` | RGBA/CDCI descriptor is missing the required FrameLayout field. | Encoding | —✓ | —✓ | 6.1.1✓ error | 6.1.1✓ error | 7.1.2✓ error |
| `ST2067-21/RequiredColorPrimaries` | RGBA/CDCI descriptor is missing the required ColorPrimaries field. | Encoding | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/RequiredTransferCharacteristic` | RGBA/CDCI descriptor is missing the required TransferCharacteristic field. | Encoding | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/RequiredPictureCompression` | RGBA/CDCI descriptor is missing the required PictureCompression field. | Encoding | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/RequiredComponentDepth` | CDCI descriptor is missing the required ComponentDepth field. | Encoding | —✓ | —✓ | 6.4.1✓ error | 6.4.1✓ error | 7.4.1✓ error |
| `ST2067-21/AlphaTransparency` | Alpha transparency mode is not permitted in App2E. | Video | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | —✓ |
| `ST2067-21/CodingEquationsMissing` | CodingEquations field is absent from the picture descriptor. | Video | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/ColorPrimariesMissing` | ColorPrimaries field is absent from the picture descriptor. | Video | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/FieldDominance` | FieldDominance value is not permitted for the declared FrameLayout. | Video | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/FrameLayout` | FrameLayout value is not in the permitted set for App2E. | Video | —✓ | —✓ | 6.2.1.3✓ error | 6.2.1.3✓ error | 7.2.1.4✓ error |
| `ST2067-21/FrameLayoutInterlaced` | Image frame structure (progressive or interlaced) does not fit the closest permitted column of the edition's image-characteristics table. | Video | —✓ | —✓ | 5.2✓ error | 5.2✓ error | 6.2.1✓ error |
| `ST2067-21/StereoscopicInterlaced` | A stereoscopic image (used by the LeftEye or RightEye of a stereoscopic Resource) is interlaced; the edition's image-characteristics table allows stereoscopic images only in its progressive columns. | Video | —✓ | —✓ | 5.2✓ error | 5.2✓ error | 6.2.1✓ error |
| `ST2067-21/ImageAlignmentOffset` | ImageAlignmentOffset must be zero. | Video | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/ImageEndOffset` | ImageEndOffset must be zero. | Video | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/ImageStartOffset` | ImageStartOffset must be zero. | Video | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/SampledHeight` | SampledHeight must equal StoredHeight. | Video | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/SampledWidth` | SampledWidth must equal StoredWidth. | Video | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/SampledXOffset` | SampledXOffset must be zero. | Video | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/SampledYOffset` | SampledYOffset must be zero. | Video | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/StoredF2Offset` | StoredF2Offset must be zero. | Video | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/TransferCharacteristicMissing` | TransferCharacteristic field is absent from the picture descriptor. | Video | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/TransferCharacteristicUnknown` | TransferCharacteristic UL is present but not a recognized value. | Video | — | — | 6.2.2✓ error | 6.2.2✓ error | 7.2.2✓ error |
| `ST2067-21/CodingEquationsUnknown` | CodingEquations UL is present but not a recognized value. | Video | — | — | 6.2.3✓ error | 6.2.3✓ error | 7.2.3✓ error |
| `ST2067-21/ColorPrimariesUnknown` | ColorPrimaries UL is present but not a recognized value. | Video | — | — | 6.2.4✓ error | 6.2.4✓ error | 7.2.4✓ error |
| `ST2067-21/J2KRequired` | Video essence is not JPEG 2000 encoded as required by App2E. | Encoding | —✓ | — | 6.2.5✓ error | 6.2.5✓ error | 7.2.5✓ error |
| `ST2067-21/AlphaMaxRef` | AlphaMaxRef value is not permitted. | Video | —✓ | —✓ | 6.3.1✓ error | 6.3.1✓ error | 7.3.1✓ error |
| `ST2067-21/AlphaMinRef` | AlphaMinRef value is not permitted. | Video | —✓ | —✓ | 6.3.1✓ error | 6.3.1✓ error | 7.3.1✓ error |
| `ST2067-21/ComponentMaxRef` | ComponentMaxRef value is not in the permitted range. | Video | —✓ | —✓ | 6.3.1✓ error | 6.3.1✓ error | 7.3.1✓ error |
| `ST2067-21/ComponentMinRef` | ComponentMinRef value is not in the permitted range. | Video | —✓ | —✓ | 6.3.1✓ error | 6.3.1✓ error | 7.3.1✓ error |
| `ST2067-21/Palette` | Palette is present; palette images are not permitted in App2E. | Video | —✓ | —✓ | 6.3.1✓ error | 6.3.1✓ error | 7.3.1✓ error |
| `ST2067-21/PaletteLayout` | PaletteLayout is present; palette layout is not permitted in App2E. | Video | —✓ | —✓ | 6.3.1✓ error | 6.3.1✓ error | 7.3.1✓ error |
| `ST2067-21/ScanningDirection` | ScanningDirection value is not in the permitted set. | Video | —✓ | —✓ | 6.3.1✓ error | 6.3.1✓ error | 7.3.1✓ error |
| `ST2067-21/AlphaSampleDepth` | AlphaSampleDepth value is not permitted. | Video | —✓ | —✓ | 6.4.1✓ error | 6.4.1✓ error | 7.4.1✓ error |
| `ST2067-21/ColorSiting` | ColorSiting value is not in the permitted set. | Video | —✓ | —✓ | 6.4.1✓ error | 6.4.1✓ error | 7.4.1✓ error |
| `ST2067-21/ComponentDepth` | ComponentDepth is missing, or the pixel bit depth is not permitted for the image characteristics. | Video | —✓ | —✓ | 6.4.1✓ error | 6.4.1✓ error | 7.4.1✓ error |
| `ST2067-21/HorizontalSubsampling` | HorizontalSubsampling value is not in the permitted set. | Video | —✓ | —✓ | 6.4.2✓ error | 6.4.2✓ error | 7.4.2✓ error |
| `ST2067-21/PaddingBits` | PaddingBits must be zero. | Video | —✓ | —✓ | 6.4.1✓ error | 6.4.1✓ error | 7.4.1✓ error |
| `ST2067-21/ReversedByteOrder` | ReversedByteOrder flag is set; byte reversal is not permitted. | Video | —✓ | —✓ | 6.4.1✓ error | 6.4.1✓ error | 7.4.1✓ error |
| `ST2067-21/VerticalSubsampling` | VerticalSubsampling is present with a value other than 01h (an absent item defaults to 1). | Video | —✓ | —✓ | 6.4.1✓ error | 6.4.1✓ error | 7.4.1✓ error |
| `ST2067-21/CodingStyle` | JPEG 2000 codestream coding style is not compliant. | Encoding | —✓ | —✓ | 6.5.1✓ error | 6.5.1✓ error | 7.5.1✓ error |
| `ST2067-21/J2CLayout` | JPEG 2000 codestream layout does not meet App2E requirements. | Encoding | —✓ | —✓ | 6.5.1✓ error | 6.5.1✓ error | 7.5.1✓ error |
| `ST2067-21/Jpeg2000SubDescriptor` | JPEG2000SubDescriptor is absent or incomplete. | Encoding | —✓ | —✓ | 6.5.1✓ warning | 6.5.1✓ warning | 7.5.1✓ warning |
| `ST2067-21/J2KHtNotAllowed` | JPEG 2000 HT (ISO 15444-15) is not permitted by App2E 2020. | Encoding | —✓ | — | 5.5.2✓ error | —✓ | —✓ |
| `ST2067-21/J2K4KResolution` | JPEG 2000 IMF 4K Profile: stored resolution is outside the permitted range. | Encoding | —✓ | — | 5.5.2✓ error | 5.5.2✓ error | 6.5.2✓ error |
| `ST2067-21/J2K2KResolution` | JPEG 2000 IMF 2K Profile: stored resolution is outside the permitted range. | Encoding | —✓ | — | 5.5.2✓ error | 5.5.2✓ error | 6.5.2✓ error |
| `ST2067-21/J2KBcpResolution` | JPEG 2000 Broadcast Contribution Profile: stored resolution is outside the permitted range. | Encoding | —✓ | — | 5.5.2✓ error | 5.5.2✓ error | 6.5.2✓ error |
| `ST2067-21/J2KProfileNotAllowed` | The JPEG 2000 profile is not listed in the edition's JPEG 2000 profile table. | Encoding | —✓ | — | 5.5.2✓ error | 5.5.2✓ error | —✓ |
| `ST2067-21/HomogeneousImageEssence` | Image essence characteristics or the JPEG 2000 profile differ between the image descriptors of one composition. | Video | —✓ | —✓ | 7.2✓ error | 7.2✓ error | 8.2✓ error |
| `ST2067-21/SegmentDurationMultiple` | Segment duration must be an integer multiple of 5 edit units. | Timing | —✓ | —✓ | 7.4✓ error | 7.4✓ error | 8.3.2✓ error |
| `ST2067-21/J2KExtendedCapabilities` | J2KExtendedCapabilities shall be present when ISO/IEC 15444-15 (HTJ2K) coding is used, but it is missing. | Encoding | —✓ | —✓ | —✓ | 6.5.1✓ error | 7.5.1✓ error |
| `ST2067-21/HtIrvParameterBMax` | HTJ2K irreversible (APP2.HT.IRV) codestream: the MAGB_P set signalled in Ccap15 allows parameter B above 31. APP2.HT.REV is not checked: Table H.1 gives its B as a value calculated per Table H.2, not a limit (SMPTE st2067-21 issue 7, open for REV). | Encoding | —✓ | —✓ | —✓ | —✓ | H✓ error |
| `ST2067-21/HtIrvParameterBRecommended` | HTJ2K irreversible (APP2.HT.IRV) codestream: the MAGB_P set signalled in Ccap15 allows parameter B above the recommended value for its bit depth and multiple component transform. | Encoding | —✓ | —✓ | —✓ | —✓ | H✓ warning |
| `ST2067-21/J2K8KResolution` | JPEG 2000 IMF 8K Profile: stored resolution is outside the permitted range. | Encoding | —✓ | —✓ | —✓ | —✓ | 6.5.2✓ error |
| `ST2067-21/RefLevelMissing` | Black Ref Level, White Ref Level or Color Range is absent from a CDCI descriptor. | Video | —✓ | —✓ | 6.4.1✓ error | 6.4.1✓ error | 7.4.1✓ error |
| `ST2067-21/DisplayF2Offset` | DisplayF2Offset is absent where the edition requires it (2020: always; 2023 and 2026: interlaced structure). | Video | —✓ | —✓ | 6.2.1✓ error | 6.2.1✓ error | 7.2.1.1✓ error |
| `ST2067-21/J2CLayoutValue` | J2CLayout is not { 'R', x, 'G', x, 'B', x, 0, ... } (R'G'B') or { 'Y', x, 'U', x, 'V', x, 0, ... } (Y'C'BC'R), where x is the pixel bit depth. | Encoding | —✓ | —✓ | 6.5.2✓ error | 6.5.2✓ error | 7.5.2✓ error |
| `ST2067-21/PictureEssenceCoding` | Picture Essence Coding is a JPEG 2000 node label that identifies no profile and operating level, or (2023, 2026) an HT-J2K label other than 06.0E.2B.34.04.01.01.0D.04.01.02.02.03.01.08.01. | Encoding | —✓ | 6.1.4✓ error | 6.2.5✓ error | 6.2.5✓ error | 7.2.5✓ error |
| `ST2067-21/HtCodestreamConstraints` | HT-J2K codestream parameters carried by the JPEG 2000 sub-descriptor (Rsiz, CAP, SIZ, COD) break the HT-J2K constraints table (2023 Table I.1, 2026 Table H.1). | Encoding | —✓ | —✓ | —✓ | I✓ error | H✓ error |
| `ST2067-21/StoredSize` | StoredWidth or StoredHeight is not the image size the JPEG 2000 sub-descriptor gives (Xsiz - XOsiz, Ysiz - YOsiz): the frame size for progressive images, the field size for interlaced ones. | Video | —✓ | —✓ | 6.2.1.1✓ error | 6.2.1.1✓ error | 7.2.1.2✓ error |
| `ST2067-21/DisplayF2OffsetProgressive` | DisplayF2Offset is present for a progressive image; the 2023 and 2026 descriptor tables say it should not be. | Video | —✓ | —✓ | —✓ | 6.2.1✓ warning | 7.2.1.1✓ warning |
| `ST2067-21/MasteringDisplayAllOrNone` | The image descriptor has some but not all of the four mastering display items (primaries, white point, maximum and minimum luminance). | Video | —✓ | 6.1.5✓ error | 6.2.7✓ error | 6.2.7✓ error | 7.2.7✓ error |
| `ST2067-21/MasteringDisplayNotAllowed` | The image descriptor has a mastering display item, but its COLOR system is not one with which the edition allows them. | Video | —✓ | 6.1.5✓ error | 6.2.7✓ error | 6.2.7✓ error | 7.2.7✓ error |
| `ST2067-21/ColorPrimaryValue` | A ColorPrimary of the mastering display primaries or white point does not have an X and a Y that are integers from 0 to 65535 (UInt16). | Video | —✓ | C.2✓ error | B.2✓ error | B.2✓ error | B.2✓ error |
| `ST2067-21/ThreeColorPrimariesCount` | MasteringDisplayPrimaries does not hold exactly three ColorPrimary values. | Video | —✓ | C.2✓ error | B.2✓ error | B.2✓ error | B.2✓ error |
| `ST2067-21/MasteringDisplayPrimariesOrder` | The three mastering display primaries are not ordered largest x first, largest y second, the other third. | Video | —✓ | C.2✓ warning | B.2✓ warning | B.2✓ warning | B.2✓ warning |

## SMPTE ST 2067-50 — Application #5 ACES

| Rule | Description | Category | 2018 |
|------|-------------|----------|------|
| `ST2067-50/ApplicationIdentification` | The ApplicationIdentification element shall include the value of Table 15 (§9.1). | Metadata | 9.1✓ error |
| `ST2067-50/ImageDescriptorNotRgba` | The Top-Level File Package of an Image Track File shall reference an RGBA Picture Essence Descriptor (§8.2.1). | Video | 8.2.1✓ error |
| `ST2067-50/EssenceContainer` | The image essence shall be frame-wrapped as specified in ST 2065-5 (§8.2.1): the descriptor's ContainerFormat shall be the MXF-GC Frame-wrapped ACES Pictures label 060e2b34.0401010d.0d010301.02190100 (ST 2065-5:2016 §8.1, Table 5). | Container | 8.2.1✓ error |
| `ST2067-50/PictureEssenceCoding` | An Image Track File shall conform to ST 2065-5 (§5.2), whose Picture Essence Coding item shall be present and shall be the ACES uncompressed monoscopic label without alpha (060e2b34.0401010d.04010202.03040100) or with alpha (….03040200) (ST 2065-5:2016 §8.2, Table 10). | Encoding | 5.2✓ error |
| `ST2067-50/TransferCharacteristic` | An Image Track File shall conform to ST 2065-5 (§5.2), whose Transfer Characteristic item shall be present and shall be the linear label 060e2b34.04010106.04010101.01060000 (ST 2065-5:2016 §10.2.5, Table 10). | Video | 5.2✓ error |
| `ST2067-50/ColorPrimaries` | An Image Track File shall conform to ST 2065-5 (§5.2), whose Color Primaries item shall be present and shall be the ACES label 060e2b34.0401010d.04010101.03070000 (ST 2065-5:2016 §10.2.6, Table 10); the RGB values are ACES tristimulus values (COLOR.APP5.AP0 of clause 6.3.6). | Video | 5.2✓ error |
| `ST2067-50/DescriptorItemNotAllowed` | An Image Track File shall conform to ST 2065-5 (§5.2), under which these descriptor items shall not be present: Signal Standard, StoredF2Offset, DisplayF2Offset, Active Format Descriptor, Alpha Transparency, Image Alignment Offset, Image Start Offset, Image End Offset, FieldDominance, Coding Equations (ST 2065-5:2016 Table 10) and Component Max Ref, Component Min Ref, Alpha Max Ref, Alpha Min Ref, Palette, PaletteLayout (Table 16). | Video | 5.2✓ error |
| `ST2067-50/FrameLayout` | An Image Track File shall conform to ST 2065-5 (§5.2), whose Frame Layout item shall be 00h, full frame (ST 2065-5:2016 Table 10). | Video | 5.2✓ error |
| `ST2067-50/SampledArea` | An Image Track File shall conform to ST 2065-5 (§5.2), under which Sampled Width and Sampled Height shall be absent or equal to Stored Width and Stored Height, and SampledXOffset and SampledYOffset absent or 0 (ST 2065-5:2016 Table 10). | Video | 5.2✓ error |
| `ST2067-50/VideoLineMap` | An Image Track File shall conform to ST 2065-5 (§5.2), whose Video Line Map item shall be present and equal to {00h, 00h} (ST 2065-5:2016 Table 10). | Video | 5.2✓ error |
| `ST2067-50/ScanningDirection` | An Image Track File shall conform to ST 2065-5 (§5.2), whose ScanningDirection item shall be present and equal to 00h, left to right and top to bottom (ST 2065-5:2016 Table 16). | Video | 5.2✓ error |
| `ST2067-50/PixelLayout` | An Image Track File shall conform to ST 2065-5 (§5.2), whose PixelLayout item shall be {'B',253,'G',253,'R',253,0,…} for ACES images with channels B, G, R, or {'A',253,'B',253,'G',253,'R',253,0,…} with channels A, B, G, R (ST 2065-5:2016 §10.3.1). | Video | 5.2✓ error |
| `ST2067-50/ContainerConstraintsSubDescriptorMissing` | An Image Track File shall conform to ST 2065-5 (§5.2), whose essence container shall conform to ST 379-2 (ST 2065-5:2016 §5); an ST 379-2 encoder shall add a ContainerConstraintsSubDescriptor to the SubDescriptors of the top-most File Descriptor (ST 379-2:2010 §7). | Container | 5.2✓ error |
| `ST2067-50/FrameRate` | The frame rate shall be a rational number n/d, with n and d both UInt32 values greater than zero (§6.3.3). | Timing | 6.3.3✓ error |
| `ST2067-50/HomogeneousImageEssence` | Within a composition, all image essence characteristics of clause 6.2 shall remain constant (§9.2): frame width and height, pixel encoding, frame structure, stereoscopy, frame rate, sampling, colour components and colorimetry. | Video | 9.2✓ error |
| `ST2067-50/SegmentDuration` | If the average number of audio samples per Composition Edit Unit is not an integer, each Segment shall last a whole number of audio samples (§9.4). | Timing | 9.4✓ error |
| `ST2067-50/MasteringDisplayItems` | Either all or none of ACES Mastering Display Primaries, White Point Chromaticity, Maximum Luminance and Minimum Luminance shall be present in an ACES Picture SubDescriptor (§8.2.4.1). | Video | 8.2.4.1✓ error |
| `ST2067-50/TargetFrameCount` | There shall be no more than 500 Target Frames per Image Track File (§8.2.1). | Container | 8.2.1✓ error |
| `ST2067-50/TargetFrameItemsMissing` | A Target Frame SubDescriptor shall contain the items of Table 7 (§8.2.5.3): Target Frame Ancillary Resource ID, Media Type, Target Frame Index, Target Frame Transfer Characteristic, Target Frame Color Primaries, Target Frame Component Max Ref, Target Frame Component Min Ref and Target Frame Essence Stream ID. | Container | 8.2.5.3✓ error |
| `ST2067-50/TargetFrameAncillaryResourceId` | The Target Frame Ancillary Resource ID shall be a version 5 UUID (§8.2.5.4). | Container | 8.2.5.4✓ error |
| `ST2067-50/TargetFrameMediaType` | The Media Type of a Target Frame shall be image/tiff or image/png (§8.2.5.5, Table 8). | Container | 8.2.5.5✓ error |
| `ST2067-50/TargetFrameIndex` | The Target Frame Index shall be the index, counted from zero, of a frame of the image essence (§8.2.5.6). | Container | 8.2.5.6✓ error |
| `ST2067-50/TargetFrameAcesReference` | If present, the ACES Picture SubDescriptor Instance ID of a Target Frame SubDescriptor shall be the Instance ID of an ACES Picture SubDescriptor (§8.2.5.9). | Reference | 8.2.5.9✓ error |
| `ST2067-50/TargetFrameViewingEnvironment` | If present, the Target Frame Viewing Environment shall be the label of Table 12 (theatrical), Table 13 (HDTV) or Table 14 (HDR) (§8.2.5.10). | Container | 8.2.5.10✓ error |
| `ST2067-50/TargetFrameStreamMissing` | Each Target Frame shall be an Ancillary Resource in its own Generic Stream Partition (§8.2.1). | Video | 8.2.1✓ error |
| `ST2067-50/TargetFrameSubDescriptorCount` | If the Track File contains Target Frame Ancillary Resources, the RGBA Picture Essence Descriptor shall contain the same number of strong references to Target Frame SubDescriptors (§8.2.5.1). | Video | 8.2.5.1✓ error |
| `ST2067-50/TargetFrameFileFormat` | Target Frames shall be either encoded in TIFF, as defined in Annex C, or in PNG, as defined in Annex B (§7.2). | Video | 7.2✓ error |
| `ST2067-50/TargetFramePng` | PNG chunks shall be constrained as defined in Table 22: IHDR bit depth 16, colour type 2 or 6, no interlace; no PLTE, gAMA, iCCP or sRGB chunk (§B.2). | Video | B.2✓ error |
| `ST2067-50/TargetFrameTiffHeader` | A TIFF Target Frame shall use big-endian byte order (MM) and convey the main image in one image subfile with one Image File Directory (§C.1). | Video | C.1✓ error |
| `ST2067-50/TargetFrameTiffFields` | The TIFF fields of Table 23 shall be included in the Image File Directory of a Target Frame, set to the indicated values (§C.2). | Video | C.2✓ error |

## SMPTE ST 2067-201 — IAB Level 0 Plug-in

| Rule | Description | Category | 2019 | 2021 | 2026 |
|------|-------------|----------|------|------|------|
| `ST2067-201/CodecForbidden` | IABEssenceDescriptor: Codec item shall not be present (§5.9). | Audio | 5.9✓ error | 5.9✓ error | 5.9✓ error |
| `ST2067-201/ElectrospatialFormulationInvalid` | IABEssenceDescriptor: ElectrospatialFormulation, if present, shall be 15 — multi-channel mode default (§5.9). | Audio | 5.9✓ error | 5.9✓ error | 5.9✓ error |
| `ST2067-201/QuantizationBitsMissing` | IABEssenceDescriptor: QuantizationBits is missing; shall be 24. | Audio | 5.9✓ error | 5.9✓ error | 5.9✓ error |
| `ST2067-201/QuantizationBitsInvalid` | IABEssenceDescriptor: QuantizationBits shall be 24. | Audio | 5.9✓ error | 5.9✓ error | 5.9✓ error |
| `ST2067-201/ContainerFormatMissing` | IABEssenceDescriptor: ContainerFormat is missing. | Audio | 5.9✓ error | 5.9✓ error | 5.9✓ error |
| `ST2067-201/EssenceContainerInvalid` | IABEssenceDescriptor: ContainerFormat is not the required IAB container UL. | Audio | 5.9✓ error | 5.9✓ error | 5.9✓ error |
| `ST2067-201/AudioSamplingRateMissing` | IABEssenceDescriptor: AudioSampleRate shall be present (§5.9). | Audio | 5.9✓ error | 5.9✓ error | 5.9✓ error |
| `ST2067-201/AudioSamplingRateInvalid` | IABEssenceDescriptor: AudioSampleRate shall match the bitstream SampleRate — 48 kHz or 96 kHz per ST 2098-2. | Audio | 5.9✓ error | 5.9✓ error | 5.9✓ error |
| `ST2067-201/SoundCompressionMissing` | IABEssenceDescriptor: SoundCompression is missing. | Audio | 5.9✓ error | 5.9✓ error | 5.9✓ error |
| `ST2067-201/SoundCompressionInvalid` | IABEssenceDescriptor: SoundCompression is not the required IAB compression UL. | Audio | 5.9✓ error | 5.9✓ error | 5.9✓ error |
| `ST2067-201/ChannelCountNotZero` | IABEssenceDescriptor: ChannelCount shall be the distinguished value 0 (2019 edition). | Audio | 5.9✓ error | —✓ | —✓ |
| `ST2067-201/SubDescriptorMissing` | IABEssenceDescriptor: IABSoundfieldLabelSubDescriptor shall be present. | Audio | 5.10.2✓ error | 5.10.2✓ error | 5.10.2✓ error |
| `ST2067-201/MCATagSymbolMissing` | IABSoundfieldLabelSubDescriptor: MCATagSymbol is missing; shall be "IAB". | Audio | 5.10.4✓ error | 5.10.4✓ error | 5.10.4✓ error |
| `ST2067-201/MCATagSymbolInvalid` | IABSoundfieldLabelSubDescriptor: MCATagSymbol shall be "IAB". | Audio | 5.10.4✓ error | 5.10.4✓ error | 5.10.4✓ error |
| `ST2067-201/MCATagNameMissing` | IABSoundfieldLabelSubDescriptor: MCATagName is missing; shall be "IAB". | Audio | 5.10.3✓ error | 5.10.3✓ error | 5.10.3✓ error |
| `ST2067-201/MCATagNameInvalid` | IABSoundfieldLabelSubDescriptor: MCATagName shall be "IAB". | Audio | 5.10.4✓ error | 5.10.4✓ error | 5.10.4✓ error |
| `ST2067-201/MCALabelDictionaryIDMissing` | IABSoundfieldLabelSubDescriptor: MCALabelDictionaryID is missing. | Audio | 5.10.4✓ error | 5.10.4✓ error | 5.10.4✓ error |
| `ST2067-201/MCALabelDictionaryIDInvalid` | IABSoundfieldLabelSubDescriptor: MCALabelDictionaryID is not the required IAB label UL. | Audio | 5.10.4✓ error | 5.10.4✓ error | 5.10.4✓ error |
| `ST2067-201/IABSequenceNoResources` | IABSequence shall contain at least one Resource (§6.2). | Audio | 6.2✓ error | 6.2✓ error | 6.2.1✓ error |
| `ST2067-201/IABSequenceSourceEncodingInvalid` | IABSequence Resource.SourceEncoding does not reference an IABEssenceDescriptor (§6.2). | Audio | 6.2✓ error | 6.2✓ error | 6.2.1✓ error |
| `ST2067-201/ForbiddenMCASubDescriptor` | IAB Track File shall not contain AudioChannelLabel, SoundfieldGroupLabel or GroupOfSoundfieldGroupsLabel SubDescriptors (§5.10.2). | Audio | 5.10.2✓ error | 5.10.2✓ error | 5.10.2✓ error |
| `ST2067-201/SubDescriptorDuplicate` | IAB Track File shall contain exactly one IABSoundfieldLabelSubDescriptor (§5.10.2). | Audio | 5.10.2✓ error | 5.10.2✓ error | 5.10.2✓ error |
| `ST2067-201/MCAChannelIDForbidden` | MCAChannelID shall not be present in the IAB Soundfield Label SubDescriptor (Annex C.2). | Audio | C.2✓ error | C.2✓ error | C.2✓ error |
| `ST2067-201/EditRateNotIntegerMultiple` | IAB Track File Edit Rate shall be an integer multiple of the Main Image Virtual Track Edit Rate (§6.2). | Audio | 6.2✓ error | 6.2✓ error | 6.2.1✓ error |
| `ST2067-201/ResourceEditRateNotSampleRate` | The EditRate of an IABSequence Resource shall equal the Edit Rate of the Essence Track of the referenced IAB Track File (§6.2), which the Single Sound Essence Track clause sets to the Sample Rate of the IAB Essence Descriptor. | Audio | 6.2✓ error | 6.2✓ error | 6.2.1✓ error |
| `ST2067-201/IabChannelSubDescriptorRecommended` | Track File should carry an IABChannelSubDescriptor for each channel of each BedDefinition (§5.10.2; set defined in Annex E). | Audio | —✓ | —✓ | 5.10.2✓ info |
| `ST2067-201/ConformsToSpecificationsMissing` | IAB Track File: the ConformsToSpecifications element (Annex B) shall be present in the Preface (§5.2). | Audio | 5.2✓ error | 5.2✓ error | 5.2✓ error |
| `ST2067-201/ConformsToSpecificationsInvalid` | IAB Track File: ConformsToSpecifications shall contain a single instance of the IMF IAB Track File Level 0 UL, urn:smpte:ul:060E2B34.0401010D.01010201.02000000 (§5.2). | Audio | 5.2✓ error | 5.2✓ error | 5.2✓ error |
| `ST2067-201/EssenceNotHomogeneous` | BitDepth, FrameRate and SampleRate shall remain constant for all IAB Track Files referenced by a given IAB Virtual Track (Homogeneous Essence). | Audio | 6.2.1✓ error | 6.2.1✓ error | 6.2.2✓ error |
| `ST2067-201/EssenceTrackNotSound` | The Essence Track referencing the Immersive Audio Bitstream shall be a Sound Essence Track (§5.4): the Data Definition of its Sequence is not the Sound Essence Track label. | Audio | 5.4✓ error | 5.4✓ error | 5.4✓ error |
| `ST2067-201/EssenceTrackEditRateNotSampleRate` | The Edit Rate of the Essence Track of an IAB Track File shall equal the Sample Rate of its IAB Essence Descriptor (§5.4). | Audio | 5.4✓ error | 5.4✓ error | 5.4✓ error |
| `ST2067-201/EssenceElementInvalid` | The Immersive Audio Bitstream shall be contained in a single Sound Element whose Essence Element Key is IMF_IABEssenceClipWrappedElement, urn:smpte:ul:060E2B34.01020101.0D010301.16cc0Dnn (§5.5): the essence holds another element, no IAB element, or more than one (2026: more than one in a partition). | Audio | 5.5✓ error | 5.5✓ error | 5.5✓ error |
| `ST2067-201/IndexEditRateMismatch` | The Index Edit Rate of the index table segments of an IAB Track File shall equal the Edit Rate of its Essence Track (§5.7; 2026: §5.7.1). | Audio | 5.7✓ error | 5.7✓ error | 5.7.1✓ error |
| `ST2067-201/IndexStreamOffsetWithoutKL` | Each Index Entry shall mark the start of an Edit Unit including the Key and Length at the start of the Essence Container (§5.7.2): the Stream Offset of edit unit 0 is not the size of that Key and Length. | Audio | —✓ | —✓ | 5.7.2✓ error |
| `ST2067-201/DescriptorNotSingle` | A single IAB Essence Descriptor shall be associated with the Essence Track (§5.9): the top-level File Package describes its essence with another descriptor, a Multiple Descriptor, or more than one IAB Essence Descriptor. | Audio | 5.9✓ error | 5.9✓ error | 5.9✓ error |
| `ST2067-201/ReferenceItemMissing` | The Reference Image Edit Rate and Reference Audio Alignment Level items (ST 2067-2 Annex F.1.2 and F.1.3; 2020: E.2 and E.3) should be present in the IAB Essence Descriptor (§5.9): one of them is absent. | Audio | 5.9✓ warning | 5.9✓ warning | 5.9✓ warning |
| `ST2067-201/SoundfieldLabelItemMissing` | The items Table 4.7 (2026: Table 7) says should be present in the IAB Soundfield Label SubDescriptor (§5.10.3): 2019 and 2021 MCA Audio Content Kind, MCA Audio Element Kind, MCA Title and MCA Title Version; 2026 MCA Title, MCA Title Version, MCA Content and MCA Use Class. One of them is absent. | Audio | 5.10.3✓ warning | 5.10.3✓ warning | 5.10.3✓ warning |
| `ST2067-201/MCAContentInvalid` | If present, MCA Content shall be set according to ST 377-41:2023 §5.4 (§5.10.3 Table 7): a symbol of its Table 2, or x- followed by a private tag of 1 to 4 characters. | Audio | —✓ | —✓ | 5.10.3✓ error |
| `ST2067-201/MCAUseClassInvalid` | If present, MCA Use Class shall be set according to ST 377-41:2023 §5.5 (§5.10.3 Table 7): one of FCMP, ICMP, SMPL and SING (Table 3). | Audio | —✓ | —✓ | 5.10.3✓ error |

## SMPTE ST 2067-202 — ISXD Plug-in

| Rule | Description | Category | 2023 |
|------|-------------|----------|------|
| `ST2067-202/NamespaceUriMissing` | ISXDDataEssenceDescriptor: NamespaceURI shall be present (§9.2 Table 5, Req). | Data | 9.2✓ error |
| `ST2067-202/ISXDSequenceNoResources` | ISXDSequence shall contain at least one Resource. | Data | 6✓ error |
| `ST2067-202/ISXDSequenceSourceEncodingInvalid` | ISXDSequence Resource.SourceEncoding does not reference an ISXDDataEssenceDescriptor. | Data | 6✓ error |
| `ST2067-202/NamespaceUriMismatch` | All ISXD Track Files referenced by an ISXD Virtual Track shall have an identical NamespaceURI value (§6). | Data | 6✓ error |
| `ST2067-202/EditRateMismatch` | The Edit Rate of an ISXD Virtual Track shall be equal to the Edit Rate of the Main Image Virtual Track (§6). | Data | 6✓ error |
| `ST2067-202/ISXDVirtualTrackMissing` | A Composition that references an ISXD Track File shall contain one or more ISXD Virtual Tracks (§6). | Data | 6✓ error |
| `ST2067-202/DataEssenceCodingMissing` | ISXDDataEssenceDescriptor: DataEssenceCoding shall be present (§9.3). | Data | 9.3✓ error |
| `ST2067-202/DataEssenceCodingInvalid` | ISXDDataEssenceDescriptor: DataEssenceCoding shall be the UTF-8 Text Data Essence Coding UL (§9.3 Table 6). | Data | 9.3✓ error |
| `ST2067-202/EssenceContainerInvalid` | The Essence Container UL of an ISXD Track File, as carried in its Essence Descriptor (ContainerFormat), shall be the Frame Wrapped ISXD Container UL, urn:smpte:ul:060e2b34.04010105.0e090607.01010103 (§9.1 Table 3). | Data | 9.1✓ error |
| `ST2067-202/DataElementKeyInvalid` | Each data frame of an ISXD Track File shall be KLV-wrapped with the Frame Wrapped ISXD Data key, urn:smpte:ul:060e2b34.01020105.0e090502.01kk01nn (§8.1 Table 2), and only Data Elements are carried: an element in the essence has another key. | Data | 8.1✓ error |
| `ST2067-202/DataItemNotSingleElement` | Each Data Item of an ISXD Track File shall contain only a single Data Element (§7.4): the element count (byte 14, kk) of an ISXD data key is above 1. | Data | 7.4✓ error |
| `ST2067-202/DocumentNotXml` | Each frame-wrapped data item of an ISXD Track File shall contain a Constrained XML Document (§5.3): the value of a data element is not a well-formed XML document. | Data | 5.3✓ error |
| `ST2067-202/DocumentRootNotIdentical` | All XML documents of the ISXD stream of a Track File shall have identical root element name and namespace name (§5.3). | Data | 5.3✓ error |
| `ST2067-202/DocumentNamespaceMismatch` | The XML documents of an ISXD Track File shall be encoded with a default namespace name equal to the NamespaceURI of the ISXDDataEssenceDescriptor (§8.3): the namespace of the root element of a document, or the default namespace in scope on it, is missing or differs from NamespaceURI. | Data | 8.3✓ error |

## SMPTE ST 2067-203 — MGA S-ADM Audio Plug-in

| Rule | Description | Category | 2023 |
|------|-------------|----------|------|
| `ST2067-203/SequenceResourceNotTrackFile` | Each MGASADMSignalSequence element shall contain one or more Resource elements of type TrackFileResourceType, each referencing an MGA S-ADM Track File (§6.3.2): a Resource has no TrackFileId or no SourceEncoding, both required by TrackFileResourceType. | Audio | 6.3.2✓ error |
| `ST2067-203/VirtualTrackParameterSetMissing` | The ExtensionProperties element of the Composition Playlist shall include exactly one MGASADMVirtualTrackParameterSet for each MGA S-ADM Virtual Track (§6.3.4.1): an MGA S-ADM Virtual Track (the MGASADMSignalSequence elements sharing one TrackId) has none. | Audio | 6.3.4.1✓ error |
| `ST2067-203/VirtualTrackParameterSetDuplicate` | The ExtensionProperties element of the Composition Playlist shall include exactly one MGASADMVirtualTrackParameterSet for each MGA S-ADM Virtual Track (§6.3.4.1): an MGA S-ADM Virtual Track has more than one. | Audio | 6.3.4.1✓ error |
| `ST2067-203/VirtualTrackParameterSetIdDuplicate` | No two MGASADMVirtualTrackParameterSet instances shall have the same Id values (§6.3.4.2). | Audio | 6.3.4.2✓ error |
| `ST2067-203/VirtualTrackParameterSetOrphaned` | The TrackId of an MGASADMVirtualTrackParameterSet shall be the TrackId of the MGA S-ADM Virtual Track it describes (§6.3.4.3): no MGASADMSignalSequence in the Composition has that TrackId. | Audio | 6.3.4.3✓ error |
| `ST2067-203/VirtualTrackParameterSetInvalid` | An MGASADMVirtualTrackParameterSet element shall be as defined in Table 6 (§6.3.4.1), and each MGASADMSoundfieldGroupSelector as defined in Table 7 (Subclause 6.3.5.1): Id, TrackId and MGASADMOperationalMode exactly once and in that order, Id, TrackId and ResourceId of type dcml:UUIDType, at least one MGASoundfieldGroupLinkID (dcml:UUIDType) per MGASADMSoundfieldGroupSelector. | Audio | 6.3.4.1✓ error |
| `ST2067-203/OperationalModeUnknown` | The MGASADMOperationalMode shall be the URI of the Operational Mode to which the MGA S-ADM Virtual Track conforms (§6.3.4.4), and each Operational Mode is identified by a predefined URI (Subclause 7.1). The value is in this document's namespace (http://www.smpte-ra.org/ns/2067-203/2022) but names no Operational Mode this document defines: the only one is Operational Mode A, http://www.smpte-ra.org/ns/2067-203/2022#Operational-Mode-A (Subclause 7.2.3). An empty value names no Operational Mode either. | Audio | 6.3.4.4✓ error |
| `ST2067-203/OperationalModeNotRecognized` | An MGA S-ADM Virtual Track shall conform to an Operational Mode defined in this document or elsewhere (§7.1). Its MGASADMOperationalMode names an Operational Mode outside this document, which imferno does not know: conformance to that Operational Mode was not checked. | Audio | 7.1✓ warning |
| `ST2067-203/SoundfieldGroupSelectorDuplicate` | There shall be zero or one MGASADMSoundfieldGroupSelector elements for each Resource in the MGA S-ADM Virtual Track (§6.3.4.5): an MGASADMVirtualTrackParameterSet has more than one for one Resource. | Audio | 6.3.4.5✓ error |
| `ST2067-203/SoundfieldGroupSelectorResourceIdOrphaned` | The ResourceId of an MGASADMSoundfieldGroupSelector shall be the Id of the Resource from which soundfield groups are selected (§6.3.5.2), a Resource in the MGA S-ADM Virtual Track (Subclause 6.3.4.5): no Resource of the MGASADMSignalSequence elements with the parameter set's TrackId has that Id. | Audio | 6.3.5.2✓ error |
| `ST2067-203/SoundfieldGroupLinkIdDuplicate` | Within each MGASADMSoundfieldGroupSelector element, no MGA Soundfield Group Label SubDescriptor instance shall be referenced more than once (§6.3.4.5): two MGASoundfieldGroupLinkID elements of one MGASADMSoundfieldGroupSelector carry the same value. | Audio | 6.3.4.5✓ error |
| `ST2067-203/EditRateNotHomogeneous` | Within a given MGA S-ADM Virtual Track, the EditRate shall remain constant (§6.3.3): Resources of the MGASADMSignalSequence elements sharing one TrackId have different Edit Rates. | Audio | 6.3.3✓ error |
| `ST2067-203/EditRateNotMultipleOfMainImage` | The Edit Rate of an MGASADMSignalSequence Resource shall be an integer multiple of the Edit Rate of the Main Image Virtual Track (§6.3.2). | Audio | 6.3.2✓ error |
| `ST2067-203/TrackFileNotMGA` | Each Resource of an MGASADMSignalSequence references an MGA S-ADM Track File (Subclause 6.3.2), a Track File that contains MGA with S-ADM metadata according to ST 2127-10 (§5.1), whose top-level File Package references an MGA Sound Essence Descriptor (ST 2127-1:2022 §8.1): the File Descriptor of the referenced Track File is not an MGA Sound Essence Descriptor. | Audio | 5.1✓ error |
| `ST2067-203/TrackFileAudioSampleRate` | The AudioSampleRate of the MGA Sound Essence Descriptor shall be set either to 48000 or 96000 (§5.5.1 Table 1). | Audio | 5.5.1✓ error |
| `ST2067-203/TrackFileQuantizationBits` | The QuantizationBits of the MGA Sound Essence Descriptor shall be set to 24 (§5.5.1 Table 1). | Audio | 5.5.1✓ error |
| `ST2067-203/TrackFileSoundCompression` | For the SoundCompression of the MGA Sound Essence Descriptor, §5.5.1 Table 1 refers to Subclause 6.2 of ST 2127-1:2022, and ST 2127-10:2022 §6 constrains it to MGAAudioEssenceUncompressedSoundCoding (urn:smpte:ul:060e2b34.0401010d.04020201.02010000): the item is absent or has another value. | Audio | 5.5.1✓ error |
| `ST2067-203/TrackFileReferenceItemMissing` | The Reference Audio Alignment Level and Reference Image Edit Rate items (ST 2067-2:2020 Annex E.3 and E.2) should be present in the MGA Sound Essence Descriptor (§5.5.1 Table 1): one of them is absent. | Audio | 5.5.1✓ warning |
| `ST2067-203/TrackFileElectrospatialFormulation` | If present, the Electro-Spatial Formulation item of the MGA Sound Essence Descriptor shall be 15, multi-channel mode default (§5.5.1 Table 1). | Audio | 5.5.1✓ error |
| `ST2067-203/IndexTableRandomAccess` | The Index Table shall be present and the Random Access flag of the Index Entry Array shall be 1 for all Edit Units (§5.2): the Track File has no index table segment, a segment without an Index Entry Array, or an Index Entry whose Random Access flag is 0. | Audio | 5.2✓ error |
| `ST2067-203/TrackFileNotClipWrapped` | The MGA S-ADM Signal shall be clip-wrapped, as specified in ST 2127-1 (§5.4): the Essence Container label of the MGA Sound Essence Descriptor is not MXF-GC Clip-wrapped MGA (urn:smpte:ul:060e2b34.0401010d.0d010301.02250200, ST 2127-1:2022 Table 4). | Audio | 5.4✓ error |
| `ST2067-203/ContainerConstraintsSubDescriptorMissing` | An MGA S-ADM Track File contains MGA with S-ADM metadata according to ST 2127-10 (§5.1), mapped into the Constrained MXF Generic Container (ST 2127-1:2022 §4.2); encoders that conform to ST 379-2:2010 shall add a ContainerConstraintsSubDescriptor to the SubDescriptors of the top-most File Descriptor (ST 379-2:2010 §7): the MGA Sound Essence Descriptor has none. | Audio | 5.1✓ error |
| `ST2067-203/SADMSectionCount` | The MGA S-ADM Signal shall contain exactly one MGA Audio Metadata section carrying S-ADM metadata (§4.2; Subclause 5.3 likewise): no MGA Audio Metadata SubDescriptor, or more than one, lists the Serial Audio Definition Model Metadata Payload UL (ST 2127-10:2022 Table 1). | Audio | 4.2✓ error |
| `ST2067-203/SADMSectionIdentifier` | The MGA Audio Metadata section carrying S-ADM metadata shall use Identifier Value 0x02 (Audio Metadata Payload) as defined in Table 2 of ST 2127-1:2022 (§4.2): its MGAAudioMetadataIdentifier is another value. | Audio | 4.2✓ error |
| `ST2067-203/SADMSectionNotFirst` | The MGA Audio Metadata section carrying S-ADM metadata shall follow the MGA Audio Essence section, so its index value equals 1 (§4.2): its MGAAudioMetadataIndex is another value. | Audio | 4.2✓ error |
| `ST2067-203/AudioMetadataPackUsed` | MGA Audio Metadata sections shall not use Identifier Value 0x01 (Audio Metadata Pack) as defined in Table 2 of ST 2127-1:2022 (§4.2): an MGA Audio Metadata SubDescriptor has MGAAudioMetadataIdentifier 1. | Audio | 4.2✓ error |
| `ST2067-203/SADMSubDescriptorMismatch` | An MGA S-ADM Track File contains MGA with S-ADM metadata according to ST 2127-10 (§5.1): exactly one S-ADM Audio Metadata SubDescriptor shall be present for each Serial Audio Definition Model Metadata Payload UL in the MGAAudioMetadataPayloadULArray of the MGA Audio Metadata SubDescriptors (ST 2127-10:2022 §8), its SADMMetadataSectionLinkID being the MGA Link ID of the section carrying that UL (Table 3). The numbers differ, or a SADMMetadataSectionLinkID names no such section. | Audio | 5.1✓ error |
| `ST2067-203/SADMProfileLevelULBatchMissing` | SADMProfileLevelULBatch should be present in the S-ADM Audio Metadata SubDescriptor and identify the Profile and Level to which the S-ADM metadata stream complies (§5.5.2 Table 2): it is absent. | Audio | 5.5.2✓ warning |
| `ST2067-203/ForbiddenMCASubDescriptor` | An MGA S-ADM Track File shall not contain instances of AudioChannelLabelSubDescriptor, SoundfieldGroupLabelSubDescriptor, or GroupOfSoundfieldGroupsLabelSubDescriptor (§5.6.1). | Audio | 5.6.1✓ error |
| `ST2067-203/SoundfieldGroupLabelForSupplementalSection` | An MGA S-ADM Track File shall not contain instances of the MGA Soundfield Group Label SubDescriptor for soundfield groups described in MGA Audio Metadata sections with an index value of 2 or higher (§5.6.1): the MGAMetadataSectionLinkID of an MGA Soundfield Group Label SubDescriptor is the MGALinkID of such a section. | Audio | 5.6.1✓ error |
| `ST2067-203/SoundfieldGroupLabelValue` | In an MGA Soundfield Group Label SubDescriptor, MCALabelDictionaryID shall be the MGA Soundfield UL of ST 2127-1:2022 Table 13, MCATagSymbol 'MGASf' and MCATagName 'MGA Soundfield' (§5.6.2 Table 3); for a channel-based S-ADM configuration the values of ST 377-42 may be used instead, a symbol from ST 377-42 prepended with 'sg'. A label with the MGA Soundfield UL has another symbol or name, or a label with another UL has a symbol that does not start with 'sg'. | Audio | 5.6.2✓ error |
| `ST2067-203/MCATagNameMissing` | MCATagName shall be present in each MGA Soundfield Group Label SubDescriptor (§5.6.2 Table 3). | Audio | 5.6.2✓ error |
| `ST2067-203/MCAChannelIDPresent` | MCAChannelID shall not be present in an MGA Soundfield Group Label SubDescriptor (§5.6.2 Table 3). | Audio | 5.6.2✓ error |
| `ST2067-203/SoundfieldGroupLabelItemMissing` | MCAContent, MCAUseClass, MCATitle and MCATitleVersion should be present in each MGA Soundfield Group Label SubDescriptor (§5.6.2 Table 3): one of them is absent. | Audio | 5.6.2✓ warning |
| `ST2067-203/ResourceEditRateNotTrackFile` | The EditRate of each Resource of an MGASADMSignalSequence shall be set to a value equal to the Edit Rate of the Essence Track in the referenced MXF file (§6.3.2): they differ. | Audio | 6.3.2✓ error |
| `ST2067-203/AudioSampleRateNotHomogeneous` | Within a given MGA S-ADM Virtual Track, the audio sampling rate of the MGA S-ADM Signal shall remain constant (§6.3.3): Track Files referenced by the Virtual Track have different AudioSampleRate values. | Audio | 6.3.3✓ error |
| `ST2067-203/SoundfieldGroupLinkIdNotInTrackFile` | The value of each MGASoundfieldGroupLinkID element shall be the MCALinkID of one MGA Soundfield Group Label SubDescriptor present in the MGA S-ADM Track File referenced by the Resource identified by the ResourceId element (§6.3.5.3; Subclause 6.3.4.5 likewise): no such label has that MCALinkID. | Audio | 6.3.5.3✓ error |
| `ST2067-203/OperationalModeALabelItems` | In an MGA S-ADM Track File of an MGA S-ADM Virtual Track in Operational Mode A, ADMAudioProgrammeID shall be present in each MGA Soundfield Group Label SubDescriptor, and ADMAudioContentID and ADMAudioObjectID shall not be present (§7.2.2 Table 8). | Audio | 7.2.2✓ error |

## SMPTE ST 2067-204 — Audio with ADM Metadata Plug-in

| Rule | Description | Category | 2026-05 |
|------|-------------|----------|------|
| `ST2067-204/SequenceResourceNotTrackFile` | Each ADMAudioSequence element shall contain one or more Resource elements of type TrackFileResourceType, each referencing an ADM Audio Track File (§6.3.2): a Resource has no TrackFileId or no SourceEncoding, both required by TrackFileResourceType. | Audio | 6.3.2✓ error |
| `ST2067-204/VirtualTrackParameterSetMissing` | The ExtensionProperties element of the Composition Playlist shall include exactly one ADMAudioVirtualTrackParameterSet for each ADM Audio Virtual Track (§6.3.4.1): an ADM Audio Virtual Track (the ADMAudioSequence elements sharing one TrackId) has none. | Audio | 6.3.4.1✓ error |
| `ST2067-204/VirtualTrackParameterSetDuplicate` | The ExtensionProperties element of the Composition Playlist shall include exactly one ADMAudioVirtualTrackParameterSet for each ADM Audio Virtual Track (§6.3.4.1): an ADM Audio Virtual Track has more than one. | Audio | 6.3.4.1✓ error |
| `ST2067-204/VirtualTrackParameterSetIdDuplicate` | No two ADMAudioVirtualTrackParameterSet instances shall have the same Id values (§6.3.4.2). | Audio | 6.3.4.2✓ error |
| `ST2067-204/VirtualTrackParameterSetOrphaned` | The TrackId of an ADMAudioVirtualTrackParameterSet shall be the TrackId of the ADM Audio Virtual Track it describes (§6.3.4.3): no ADMAudioSequence in the Composition has that TrackId. | Audio | 6.3.4.3✓ error |
| `ST2067-204/VirtualTrackParameterSetInvalid` | An ADMAudioVirtualTrackParameterSet element shall be as defined in Table 5 (§6.3.4.1), and each ADMSoundfieldGroupSelector as defined in Table 6 (Subclause 6.3.5.1): Id, TrackId and ADMOperationalMode exactly once and in that order, Id, TrackId and ResourceId of type dcml:UUIDType, at least one ADMSoundfieldGroupLinkID (dcml:UUIDType) per ADMSoundfieldGroupSelector. | Audio | 6.3.4.1✓ error |
| `ST2067-204/OperationalModeUnknown` | The ADMOperationalMode shall be the URI of the Operational Mode to which the ADM Audio Virtual Track conforms (§6.3.4.4), and each Operational Mode is identified by a predefined URI (Subclause 7.1). The value is in this document's namespace (http://www.smpte-ra.org/ns/2067-204/2022) but names no Operational Mode this document defines: the only one is Operational Mode A, http://www.smpte-ra.org/ns/2067-204/2022#Operational-Mode-A (Subclause 7.2.3). An empty value names no Operational Mode either. | Audio | 6.3.4.4✓ error |
| `ST2067-204/OperationalModeNotRecognized` | An ADM Audio Virtual Track shall conform to an Operational Mode defined in this document or elsewhere (§7.1). Its ADMOperationalMode names an Operational Mode outside this document, which imferno does not know: conformance to that Operational Mode was not checked. | Audio | 7.1✓ warning |
| `ST2067-204/SoundfieldGroupSelectorDuplicate` | There shall be zero or one ADMSoundfieldGroupSelector elements for each Resource in the ADM Audio Virtual Track (§6.3.4.5): an ADMAudioVirtualTrackParameterSet has more than one for one Resource. | Audio | 6.3.4.5✓ error |
| `ST2067-204/SoundfieldGroupSelectorResourceIdOrphaned` | The ResourceId of an ADMSoundfieldGroupSelector shall be the Id of the Resource from which soundfield groups are selected (§6.3.5.2), a Resource in the ADM Audio Virtual Track (Subclause 6.3.4.5): no Resource of the ADMAudioSequence elements with the parameter set's TrackId has that Id. | Audio | 6.3.5.2✓ error |
| `ST2067-204/SoundfieldGroupLinkIdDuplicate` | Within each ADMSoundfieldGroupSelector element, no ADMSoundfieldGroupLabelSubDescriptor instance shall be referenced more than once (§6.3.4.5): two ADMSoundfieldGroupLinkID elements of one ADMSoundfieldGroupSelector carry the same value. | Audio | 6.3.4.5✓ error |
| `ST2067-204/EditRateNotHomogeneous` | Within a given ADM Audio Virtual Track, the EditRate shall remain constant (§6.3.3): Resources of the ADMAudioSequence elements sharing one TrackId have different Edit Rates. | Audio | 6.3.3✓ error |
| `ST2067-204/TrackFileNotWAVEPCM` | Each Resource of an ADMAudioSequence references an ADM Audio Track File (Subclause 6.3.2), which shall comply with Subclause 5.3.4 ("Audio Track Files → Wave Audio Essence Descriptor") of ST 2067-2:2020 (§5.1): the File Descriptor of the referenced Track File is not a Wave Audio Essence Descriptor. | Audio | 5.1✓ error |
| `ST2067-204/TrackFileChannelAssignment` | The Channel Assignment item of the Wave Audio Essence Descriptor of an ADM Audio Track File shall be equal to the AudioLabelingFrameworkADMContent label defined in ST 2131 (urn:smpte:ul:060e2b34.0401010d.04020210.05010000) (§5.1): it is absent or another label. | Audio | 5.1✓ error |
| `ST2067-204/ForbiddenMCASubDescriptor` | An ADM Audio Track File shall not contain instances of AudioChannelLabelSubDescriptor, SoundfieldGroupLabelSubDescriptor, or GroupOfSoundfieldGroupsLabelSubDescriptor (§5.4.1). | Audio | 5.4.1✓ error |
| `ST2067-204/ResourceEditRateNotTrackFile` | The EditRate of each Resource of an ADMAudioSequence shall be set to a value equal to the Edit Rate of the Essence Track in the referenced MXF file (§6.3.2): they differ. | Audio | 6.3.2✓ error |
| `ST2067-204/AudioSampleRateNotHomogeneous` | Within a given ADM Audio Virtual Track, the audio sampling rate of the ADM Audio Track Files shall remain constant (§6.3.3): Track Files referenced by the Virtual Track have different AudioSampleRate values. | Audio | 6.3.3✓ error |

## SMPTE ST 2067-100 — Output Profile List

| Rule | Description | Category | 2014 |
|------|-------------|----------|------|
| `ST2067-100/DuplicateAlias` | No two Alias elements of the AliasList shall have the same value (§5.2.9). | Reference | 5.2.9✓ error |
| `ST2067-100/DuplicateMacroName` | No two Macro elements of the MacroList shall have the same Name value (§5.2.10). | Reference | 5.2.10✓ error |
| `ST2067-100/SignerWithoutSignature` | If the Signer element is present, the Signature element shall also be present (§5.2.11). | Structure | 5.2.11✓ error |
| `ST2067-100/SignatureWithoutSigner` | If the Signature element is present, the Signer element shall be present (§5.2.12). | Structure | 5.2.12✓ error |
| `ST2067-100/MacroOrder` | A Macro that references the output of a second Macro shall not appear in the MacroList before the second Macro (§7). A macro that uses its own output, or a loop of macros, is reported too. | Reference | 7✓ error |
| `ST2067-100/HandleNotRelativePath` | A Handle shall be a relative-path reference URI as specified in RFC 3986 (§8.1): no scheme, not starting with a slash, only URI characters. | Structure | 8.1✓ error |
| `ST2067-100/HandleUnresolved` | A Handle names an entity in the context of the OPL: the CPL, one of its virtual tracks, a macro or a macro's output, or an alias. A Handle of one of those forms that names no such entity references nothing (§8.2). | Reference | 8.2✓ error |
| `ST2067-100/PresetNotAlone` | An Output Profile List that contains a Preset Macro shall not contain any other Macro (Annex §B). | Structure | B✓ error |

## SMPTE ST 2067-101 — OPL Common Image Definitions and Macros

| Rule | Description | Category | 2014 | 2018 |
|------|-------------|----------|------|------|
| `ST2067-101/PixelDecoderStructure` | A Pixel Decoder Macro shall be a Macro of type PixelDecoderType as specified in Table 2: an InputImageSequence with a Handle, and an OutputReferenceImageSequence (§7.1). | Structure | 7.1✓ error | 7.1✓ error |
| `ST2067-101/PixelEncoderStructure` | A Pixel Encoder Macro shall be a Macro of type PixelEncoderType as specified in Table 3: an InputReferenceImageSequence with a Handle, and an OutputImageSequence with a ColorEncoding (§8.1). | Structure | 8.1✓ error | 8.1✓ error |
| `ST2067-101/ImageCropStructure` | An Image Crop Macro shall be a Macro of type ImageCropMacroType as specified in Table 4: an InputImageSequence with a Handle, a ReferenceRectangle (Stored, Sampled, Display or Active) and an Inset, and an OutputImageSequence with a Padding and a FillColor; inset and padding values are non-negative integers (§9.1). | Structure | 9.1✓ error | 9.1✓ error |
| `ST2067-101/ImageScaleStructure` | An Image Scale Macro shall be a Macro of type ImageScaleMacroType as specified in Table 6: an input sequence with a Handle, and an output sequence with a positive Height and Width, a BoundaryCondition of null or mirror, and an Algorithm of a type derived from ScalingAlgorithmType; a Lanczos parameterA is a positive integer (§10.1). | Structure | 10.1✓ error | 10.1✓ error |
| `ST2067-101/ColorEncodingUnknown` | The ColorEncoding of a Pixel Encoder Macro shall be the URI of a Pixel Color Scheme (§8.1.2.2). A URI in an ST 2067-102 namespace whose fragment names no scheme of that edition is not one. | Reference | 8.1.2.2✓ error | 8.1.2.2✓ error |
| `ST2067-101/FillColorUnknown` | The FillColor of an Image Crop Macro shall correspond to a Pixel Color Scheme (§9.2.4.3): its xsi:type names a concrete type derived from the abstract ColorEncodingType. A FillColor without xsi:type, with a type the ST 2067-102 edition that fits this edition does not define, or with a type derived from the ColorEncodingType of the other edition of this spec, does not. | Reference | 9.2.4.3✓ error | 9.2.4.3✓ error |

## SMPTE ST 2067-102 — Common Image Pixel Color Schemes

| Rule | Description | Category | 2014 | 2017 | 2022 |
|------|-------------|----------|------|------|------|
| `ST2067-102/PixelValueOutOfRange` | A pixel value of a Pixel Color Scheme shall be a triplet of integers within the range of the scheme's triplet type (§4.2). | Structure | 4.2✓ error | 4.2✓ error | 4.2✓ error |
| `ST2067-102/DeprecatedColorScheme` | The xvYCC-YCbCr-8 and xvYCC-YCbCr-10 schemes are deprecated and should not be used; the VideoDataRange variants cover the full range (§10; also section 11). | Structure | — | — | 10✓ warning |

## SMPTE ST 2067-103 — OPL Common Audio Definition and Macros

| Rule | Description | Category | 2014 | 2021 |
|------|-------------|----------|------|------|
| `ST2067-103/AudioRoutingStructure` | An Audio Routing and Mixing Macro shall be a Macro of type AudioRoutingMixingMacroType as specified in Table 2, with output channels and input entities as in Tables 3 and 4 (§6.2). | Structure | 6.2✓ error | 6.2✓ error |
| `ST2067-103/DuplicateOutputChannelHandle` | No two OutputAudioChannel elements of the OutputEntityList shall have identical Handle elements (§6.2.1). | Reference | 6.2.1✓ error | 6.2.1✓ error |
| `ST2067-103/DuplicateInputEntityHandle` | No two InputEntity elements of an InputEntityList shall have the same Handle value (§6.3.3). | Reference | 6.3.3✓ error | 6.3.3✓ error |

## XML Schema validation

| Rule | Description | Category | CPL-2013 | CPL-2016 | CPL-2020 | PKL-2016 | DCI-PKL-2007 | SCM-2018 | OPL-2014 | AM-2014 | custom | NoSchema |
|------|-------------|----------|------|------|------|------|------|------|------|------|------|------|
| `XSD/ElementMissing` | A required element is absent (XSD minOccurs violated). | Schema | 5.1 error | 5.1 error | 5.1 error | K error | 7 error | 6.2 error | 4.2 error | 11 error | · error | — |
| `XSD/UnexpectedElement` | An element appears outside its declared content model. | Schema | 5.1 error | 5.1 error | 5.1 error | K error | 7 error | 6.2 error | 4.2 error | 11 error | · error | — |
| `XSD/PatternInvalid` | A value violates an xs:pattern facet on its type. | Schema | 5.1 error | 5.1 error | 5.1 error | K error | 7 error | 6.2 error | 4.2 error | 11 error | · error | — |
| `XSD/TypeInvalid` | A value violates its declared XSD type (built-in or restriction). | Schema | 5.1 error | 5.1 error | 5.1 error | K error | 7 error | 6.2 error | 4.2 error | 11 error | · error | — |
| `XSD/SchemaConstraintFailed` | An XSD constraint failed; see message for details. | Schema | 5.1 error | 5.1 error | 5.1 error | K error | 7 error | 6.2 error | 4.2 error | 11 error | · error | — |
| `XSD/ValidationAborted` | XSD validation aborted: the schema or the document failed to parse, or the schema could not be compiled. | Schema | 5.1 critical | 5.1 critical | 5.1 critical | K critical | 7 critical | 6.2 critical | 4.2 critical | 11 critical | · critical | — |
| `XSD/NotValidated` | XSD validation was skipped: no vendored schema covers this document's namespace. | Schema | — | — | — | — | — | — | — | — | — | · info |

## imferno engine

| Rule | Description | Category | Clause |
|------|-------------|----------|------|
| `IMFERNO/ExtensionSequenceNotValidated` | The CPL contains Sequences of a kind imferno does not validate (Extension Sequences, e.g. ST 2067-203 MGASADMSignalSequence or ST 2067-2 CommentarySequence). Their EssenceDescriptor and Track File references are counted, but their essence, their Track Files and the constraints of the specification that defines them were not checked. For ST 2067-203 MGASADMSignalSequence and ST 2067-204 ADMAudioSequence, whose CPL-level constraints imferno checks, the notice says so and names what was still not validated (the Track Files and the audio metadata). The report is therefore not fully validated (is_fully_validated = false); is_compliant is unaffected because nothing is known to be wrong. | Structure | Cpl warning |
| `IMFERNO/MarkerLabelScopeNotValidated` | A Marker Label has a scope attribute that is not one of the standard-marker scopes of the applied ST 2067-3 edition (2016, 2020). Under those editions the scope determines the permitted Label values (§6.14.1.2), and imferno does not know the values of other scopes, so the Label was not checked. Under 2013 a Label of another scope is outside that edition (§6.14.2) and nothing is reported. The report is not fully validated; is_compliant is unaffected because nothing is known to be wrong. | Metadata | Cpl warning |
| `IMFERNO/OplNotFullyValidated` | An Output Profile List was checked against ST 2067-100 and the macros of ST 2067-101, ST 2067-102 and ST 2067-103, but part of it was not: macros of other specifications (their inputs, outputs and parameters), Handles of a form those specifications do not define, Pixel Color Schemes of other specifications, Handles into a CPL that is not in the package, the audio channels an MCA Handle selects (they are in the Track Files), and whether the macros fit the essence they are applied to (image or audio, pixel representation), which only the essence shows. The notice names what was skipped; the report is not fully validated (is_fully_validated = false), and is_compliant is unaffected because nothing is known to be wrong. | Structure | Package warning |
| `IMFERNO/SequenceListUnreadable` | The CPL XML is not well-formed (e.g. an end tag whose prefix differs from its start tag, which the namespace-stripping CPL model does not notice), so its Extension Sequences could not all be collected. Sequences after that point and their references are unknown: DanglingEssenceDescriptor is not checked for this CPL and the report is not fully validated (is_fully_validated = false). The well-formedness error itself is reported by the XSD pre-pass (XSD/ValidationAborted). | Structure | Cpl warning |
| `IMFERNO/TrackFileIdentityNotValidated` | The Top-level File Package UID of an MXF Track File could not be read (its header metadata did not convert, or no single File Package is referenced by the Material Package), so its Packing List Asset Id and the CPL TrackFileIds that resolve to it were not compared with it (ST 2067-2 §6.5, 2013 §7.2 / 2016, 2020 §7.3.1). The report is not fully validated (is_fully_validated = false). | Reference | Mxf warning |
| `IMFERNO/SupplementalTrackFilesNotValidated` | A CPL uses Track Files that are not in this package (a Partial IMP, ST 2067-2:2013 §7.6 and 2016 §7.2.3; the 2020 edition, §7.1 informative, says an IMP need not hold complete compositions) and were not found in the packages it was validated with either, or were found there but their file could not be read. What depends on those Track Files was not checked: their Packing List entries against this package's, the CPL TrackFileIds against the files' own package Ids, and the audio checks across the Composition's track files. One notice per CPL, naming the Track Files. Validate the package together with the package that holds them (--with / `with` / ValidationOptions::dependencies). The report is not fully validated (is_fully_validated = false); is_compliant is unaffected because nothing is known to be wrong. | Reference | Package info |
| `IMFERNO/EditionAssumed` | The edition of a spec applied to a document (the package, a CPL, an MXF track file, the Asset Map) could not be determined: its namespace is shared by several editions and nothing in it tells them apart, or the evidence names no single one of them (for a track file: the CPLs that reference it disagree). The newest candidate was applied; the message names the namespace seen and the edition used. Also given when the ST 2067-201 edition of a CPL is inferred only from its ST 2067-2 edition (the one ST 2067-201 edition that cites it), since the CPL itself names none; and when an MXF track file, which carries no namespace, is checked against the ST 2067-2 edition its referencing CPLs agree on rather than the package's. | Structure | Package info |
| `IMFERNO/EditionConflict` | The namespace of a document allows only one edition of a spec, but other evidence in it (e.g. the ApplicationIdentification) names another edition. The namespace's edition was applied; the message names both editions and the evidence. | Structure | Package warning |
| `IMFERNO/EditionPinned` | The edition of a spec applied to a document (the package, a CPL, an MXF track file) was set by the caller: pinned by an option (coreSpec / --core-spec, cplSpec / --cpl-spec, iabSpec / --iab-spec), or following from another pinned edition (ST 2067-2, ST 2067-3, ST 2067-201) through the dated references between them; where two pins point to different editions of one spec, the pin for that spec wins, else coreSpec, then cplSpec, then iabSpec, and the notice names the pin that pointed elsewhere. The message names the edition applied, the pin it comes from, what the document itself declares and would give on its own (and whether that would have been an EditionConflict or EditionAssumed), and any evidence in the document that points elsewhere (the pin wins). For the package and CPLs reported whenever a pin was applied, also when it agrees with the document; for an MXF track file (ST 2067-2 when a cplSpec or iabSpec pin sets it, ST 377-1, ST 377-4, ST 2067-201 in one notice) only when the pins change its editions. | Structure | Package info |
| `IMFERNO/PinNotApplied` | A pin the caller gave could not be applied: a core_namespace_uri that is no Core Constraints namespace (nothing is pinned; the edition is resolved from the documents), a core_namespace_uri that disagrees with coreSpec / --core-spec (coreSpec wins), or a Core Constraints namespace URI in application_identification_uris (not applied: no validator, no pin, no evidence; pin with coreSpec / core_namespace_uri). The message names the pin and what was applied instead. Reported once per package (once per CPL when a CPL is validated on its own). | Structure | Package warning |
| `IMFERNO/DeliveryNotChecked` | The package follows ST 2067-2:2013, which defines no delivery requirements (§7: an IMP is a Packing List and the assets it references): the delivery rules of later editions (Asset Map ingest, ASSETMAP.xml name, ST 429-9 Annex A paths, VOLINDEX) were not checked. Packing List Size and Hash are checked under ST 429-8. | Structure | Package info |
| `IMFERNO/DiskChecksNotRun` | Asset presence, size and hash checks and MXF header checks were not run: the package has no local directory (in-memory XML, or remote input such as s3://). Reported only when the caller did not turn the disk checks off (skipDiskChecks / --skip-disk-checks); skipHashes has nothing to skip here. | Asset | Package info |
| `IMFERNO/OpenFailed` | MXF file could not be opened for reading. | Container | Mxf critical |
| `IMFERNO/PartitionPackParseFailed` | MXF header partition pack failed to parse. | Container | Mxf critical |
| `IMFERNO/RegXmlConversionFailed` | MXF header metadata could not be converted to RegXML. | Container | Mxf warning |
| `IMFERNO/MxfHeaderUnreadable` | MXF file could not be parsed; it may be truncated or corrupt. | Asset | Mxf warning |
| `IMFERNO/MxfFooterNotLocated` | The footer partition of the MXF file could not be located: the FooterPartition item and the Random Index Pack do not point at a footer partition pack, and the KLV items could not be walked from the header partition to the end of the file (malformed KLV or a read error). Whether the footer partition is present (ST 377-1 §6.2.7), whether an Open header is closed by it (§6.2.4) and its essence container batch (§7.1) and KAG size (ST 2067-5 §5.2.5) were therefore not checked, and the report is not fully validated (is_fully_validated = false). | Container | Mxf warning |
| `IMFERNO/EssenceContainerNotRecognised` | An essence container label in the header partition pack of an MXF file is neither an MXF Generic Container label (060e2b34.0401010x.0d010301.02..., ST 379-2 Table 4) nor an essence container label that an IMF plug-in specification prescribes for its Generic Container mapping (ST 2067-202 ISXD), nor another container kind under the SMPTE essence container node. Whether the essence of the file is wrapped in the MXF Generic Container (ST 2067-5 §5.1.2) was therefore not checked, and the report is not fully validated (is_fully_validated = false). | Container | Mxf warning |
| `IMFERNO/EncryptionNotFullyValidated` | An MXF Track File holds encrypted triplets, but its header metadata as imferno converted it shows no Cryptographic Context and no Descriptive Metadata segment (DMSegment / DescriptiveMarker) or Cryptographic Framework at all, so the chain that carries the Cryptographic Context may not have been converted. Whether the Cryptographic Context is present (ST 429-6 §5), its cipher and MIC algorithms (§6.5, §6.6) and the Cryptographic Context Links of the triplets (§7.3, §8.1) were therefore not checked. When the Descriptive Metadata is present and holds no Cryptographic Context, ST429-6/CryptographicContextMissing is reported instead. The report is not fully validated (is_fully_validated = false). | Security | Mxf warning |
| `IMFERNO/EssenceContainersDetected` | Informational trace of how many essence containers the MXF declares. | Container | Mxf info |
| `IMFERNO/IoError` | An I/O error prevented the asset from being read. | Asset | General error |
| `IMFERNO/UnreferencedAsset` | Asset is present in the AssetMap but not referenced by any CPL Virtual Track and has no SCM declaration. Likely a sidecar essence without an SCM. | Structure | Package info |
| `IMFERNO/UnlistedEssence` | File is present in the package directory but not listed in the AssetMap. The file is invisible to any conforming IMF reader. | Structure | Package info |
| `IMFERNO/ParseError` | IMF package failed to parse due to a structural error. Nothing was validated, so the report is not fully validated (is_fully_validated = false), also when the rules turn this finding off. | Structure | Package critical |
| `IMFERNO/PklParseError` | A Packing List referenced by the AssetMap could not be parsed. It was not validated, so the report is not fully validated (is_fully_validated = false), also when the rules turn this finding off. | Structure | Package error |
| `IMFERNO/XmlAssetParseError` | An XML asset could not be parsed as CPL, OPL, or SCM. It was not validated, so the report is not fully validated (is_fully_validated = false), also when the rules turn this finding off. | Structure | Package warning |
| `IMFERNO/CplUnparseable` | A Composition Playlist could not be read, so its ST 2067-3, Core Constraints and application rules were not checked. Violations found by the schema pass on its text are reported separately as Errors. The report is not fully validated (is_fully_validated = false), also when the rules turn this finding off. | Structure | Package warning |
| `IMFERNO/XmlReadError` | An XML file could not be read from disk. | Structure | Package warning |
| `IMFERNO/ReadDirError` | Could not scan the package directory. | Structure | Package info |
| `IMFERNO/DirEntryError` | Could not read a directory entry while scanning for unlisted essences. | Structure | Package info |
| `IMFERNO/PathTraversal` | An asset chunk path attempts to escape the package root directory (path traversal): lexically, or through a symbolic link whose target is outside the root. Such an asset is not read. | Structure | Package error |
| `IMFERNO/ApplicationProfileNotValidated` | Application-profile validation was not performed for the CPL: ApplicationIdentification is absent or lists URIs imferno has no validator for. | Structure | Package warning |
| `IMFERNO/ApplicationNotFullyValidated` | The CPL's Application was validated on what the CPL shows (ApplicationIdentification, the essence descriptors and the composition) and, when they are in the package, on the Track Files, but some of its requirements were not checked. For Application #5 (ST 2067-50), when the Image Track Files were not read: the ACES images (ST 2065-4 image layout and the ST 2065-5 homogeneity, wrapping and partition rules), the Target Frames (Annexes B and C, the Ancillary Resource partitions and IDs) and the descriptor values derived from the ACES image headers; when they were read, the picture element keys, the image sizes and the Target Frame partitions, count, format and TIFF and PNG constraints are checked, and the notice names what is still not: the ACES image content and the values derived from it, the ST 429-5 wrapping and SHA-1 derived IDs of the Target Frames, and the values the CPL alone does not show. For Application #2E (ST 2067-21) it is the mastering display items when the CPL XML cannot be read to its end. The notice names them; the report is not fully validated (is_fully_validated = false), and is_compliant is unaffected because nothing is known to be wrong. | Structure | Cpl warning |
| `IMFERNO/SignatureNotValidated` | The Signer and Signature of a Packing List, Composition Playlist or Sidecar Composition Map were not checked, or the signature was not verified in full. Either elements of the document nest deeper than 256 levels and imferno stops reading there, so the ST 429-8 §5.9/§5.10 checks of a Packing List or the ST 2067-2 §6.9 and ST 2067-3 §6.1.17 checks of a CPL did not run; or part of the signature could not be verified: an algorithm imferno does not verify (it verifies Canonical XML 1.0, SHA-1 and SHA-256 digests, RSA-SHA256 and RSA-SHA1 signatures), a certificate that cannot be read or has no RSA key, or a document that cannot be canonicalized (an internal DTD subset, an entity other than the predefined ones). The detail says what was skipped. The report is not fully validated (is_fully_validated = false), and is_compliant is unaffected because nothing is known to be wrong. | Structure | Package warning |
| `IMFERNO/RuleNotInEdition` | Internal: a check reported a rule against an edition whose table row says the edition does not contain it. The finding was dropped; please report this as an imferno bug. | Structure | Engine warning |

