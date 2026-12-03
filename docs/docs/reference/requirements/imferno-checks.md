---
title: imferno checks
description: The checks imferno reports that come from no SMPTE standard, and the XML schema validation.
pageType: doc-wide
outline: false
---

# imferno checks

Rules that belong to no single SMPTE standard. imferno's own checks (`IMFERNO` codes) say what it could not validate, or which edition it applied and why. The schema rules (`XSD` codes) report a document that does not conform to the XML schema of its standard; the code names the schema. Each rule has the severity it has unless [configured](/guide/config) otherwise. [Rule Codes](/reference/codes) lists every code of every standard.

## imferno engine

Test packages: 0 of 35 rules have a test package (counted per edition).

| Rule | Severity | Reports | Requirements | Test package |
|---|---|---|---|---|
| <span id="IMFERNO:Cpl/ExtensionSequenceNotValidated"></span><span id="IMFERNO/ExtensionSequenceNotValidated"></span>`IMFERNO:Cpl/ExtensionSequenceNotValidated` | warning | The CPL contains Sequences of a kind imferno does not validate (Extension Sequences, e.g. ST 2067-203 MGASADMSignalSequence or ST 2067-2 CommentarySequence). Their EssenceDescriptor and Track File references are counted, but their essence, their Track Files and the constraints of the specification that defines them were not checked. For ST 2067-203 MGASADMSignalSequence and ST 2067-204 ADMAudioSequence, whose CPL-level constraints imferno checks, the notice says so and names what was still not validated (the Track Files and the audio metadata). The report is therefore not fully validated (is_fully_validated = false); is_compliant is unaffected because nothing is known to be wrong. | — | — |
| <span id="IMFERNO:Cpl/MarkerLabelScopeNotValidated"></span><span id="IMFERNO/MarkerLabelScopeNotValidated"></span>`IMFERNO:Cpl/MarkerLabelScopeNotValidated` | warning | A Marker Label has a scope attribute that is not one of the standard-marker scopes of the applied ST 2067-3 edition (2016, 2020). Under those editions the scope determines the permitted Label values (§6.14.1.2), and imferno does not know the values of other scopes, so the Label was not checked. Under 2013 a Label of another scope is outside that edition (§6.14.2) and nothing is reported. The report is not fully validated; is_compliant is unaffected because nothing is known to be wrong. | — | — |
| <span id="IMFERNO:Package/OplNotFullyValidated"></span><span id="IMFERNO/OplNotFullyValidated"></span>`IMFERNO:Package/OplNotFullyValidated` | warning | An Output Profile List was checked against ST 2067-100 and the macros of ST 2067-101, ST 2067-102 and ST 2067-103, but part of it was not: macros of other specifications (their inputs, outputs and parameters), Handles of a form those specifications do not define, Pixel Color Schemes of other specifications, Handles into a CPL that is not in the package, the audio channels an MCA Handle selects (they are in the Track Files), and whether the macros fit the essence they are applied to (image or audio, pixel representation), which only the essence shows. The notice names what was skipped; the report is not fully validated (is_fully_validated = false), and is_compliant is unaffected because nothing is known to be wrong. | — | — |
| <span id="IMFERNO:Cpl/SequenceListUnreadable"></span><span id="IMFERNO/SequenceListUnreadable"></span>`IMFERNO:Cpl/SequenceListUnreadable` | warning | The CPL XML is not well-formed (e.g. an end tag whose prefix differs from its start tag, which the namespace-stripping CPL model does not notice), so its Extension Sequences could not all be collected. Sequences after that point and their references are unknown: DanglingEssenceDescriptor is not checked for this CPL and the report is not fully validated (is_fully_validated = false). The well-formedness error itself is reported by the XSD pre-pass (XSD/ValidationAborted). | — | — |
| <span id="IMFERNO:Mxf/TrackFileIdentityNotValidated"></span><span id="IMFERNO/TrackFileIdentityNotValidated"></span>`IMFERNO:Mxf/TrackFileIdentityNotValidated` | warning | The Top-level File Package UID of an MXF Track File could not be read (its header metadata did not convert, or no single File Package is referenced by the Material Package), so its Packing List Asset Id and the CPL TrackFileIds that resolve to it were not compared with it (ST 2067-2 §6.5, 2013 §7.2 / 2016, 2020 §7.3.1). The report is not fully validated (is_fully_validated = false). | — | — |
| <span id="IMFERNO:Package/SupplementalTrackFilesNotValidated"></span><span id="IMFERNO/SupplementalTrackFilesNotValidated"></span>`IMFERNO:Package/SupplementalTrackFilesNotValidated` | info | A CPL uses Track Files that are not in this package (a Partial IMP, ST 2067-2:2013 §7.6 and 2016 §7.2.3; the 2020 edition, §7.1 informative, says an IMP need not hold complete compositions) and were not found in the packages it was validated with either, or were found there but their file could not be read. What depends on those Track Files was not checked: their Packing List entries against this package's, the CPL TrackFileIds against the files' own package Ids, and the audio checks across the Composition's track files. One notice per CPL, naming the Track Files. Validate the package together with the package that holds them (--with / `with` / ValidationOptions::dependencies). The report is not fully validated (is_fully_validated = false); is_compliant is unaffected because nothing is known to be wrong. | — | — |
| <span id="IMFERNO:Package/EditionAssumed"></span><span id="IMFERNO/EditionAssumed"></span>`IMFERNO:Package/EditionAssumed` | info | The edition of a spec applied to a document (the package, a CPL, an MXF track file, the Asset Map) could not be determined: its namespace is shared by several editions and nothing in it tells them apart, or the evidence names no single one of them (for a track file: the CPLs that reference it disagree). The newest candidate was applied; the message names the namespace seen and the edition used. Also given when the ST 2067-201 edition of a CPL is inferred only from its ST 2067-2 edition (the one ST 2067-201 edition that cites it), since the CPL itself names none; and when an MXF track file, which carries no namespace, is checked against the ST 2067-2 edition its referencing CPLs agree on rather than the package's. | — | — |
| <span id="IMFERNO:Package/EditionConflict"></span><span id="IMFERNO/EditionConflict"></span>`IMFERNO:Package/EditionConflict` | warning | The namespace of a document allows only one edition of a spec, but other evidence in it (e.g. the ApplicationIdentification) names another edition. The namespace's edition was applied; the message names both editions and the evidence. | — | — |
| <span id="IMFERNO:Package/EditionPinned"></span><span id="IMFERNO/EditionPinned"></span>`IMFERNO:Package/EditionPinned` | info | The edition of a spec applied to a document (the package, a CPL, an MXF track file) was set by the caller: pinned by an option (coreSpec / --core-spec, cplSpec / --cpl-spec, iabSpec / --iab-spec), or following from another pinned edition (ST 2067-2, ST 2067-3, ST 2067-201) through the dated references between them; where two pins point to different editions of one spec, the pin for that spec wins, else coreSpec, then cplSpec, then iabSpec, and the notice names the pin that pointed elsewhere. The message names the edition applied, the pin it comes from, what the document itself declares and would give on its own (and whether that would have been an EditionConflict or EditionAssumed), and any evidence in the document that points elsewhere (the pin wins). For the package and CPLs reported whenever a pin was applied, also when it agrees with the document; for an MXF track file (ST 2067-2 when a cplSpec or iabSpec pin sets it, ST 377-1, ST 377-4, ST 2067-201 in one notice) only when the pins change its editions. | — | — |
| <span id="IMFERNO:Package/PinNotApplied"></span><span id="IMFERNO/PinNotApplied"></span>`IMFERNO:Package/PinNotApplied` | warning | A pin the caller gave could not be applied: a core_namespace_uri that is no Core Constraints namespace (nothing is pinned; the edition is resolved from the documents), a core_namespace_uri that disagrees with coreSpec / --core-spec (coreSpec wins), or a Core Constraints namespace URI in application_identification_uris (not applied: no validator, no pin, no evidence; pin with coreSpec / core_namespace_uri). The message names the pin and what was applied instead. Reported once per package (once per CPL when a CPL is validated on its own). | — | — |
| <span id="IMFERNO:Package/DeliveryNotChecked"></span><span id="IMFERNO/DeliveryNotChecked"></span>`IMFERNO:Package/DeliveryNotChecked` | info | The package follows ST 2067-2:2013, which defines no delivery requirements (§7: an IMP is a Packing List and the assets it references): the delivery rules of later editions (Asset Map ingest, ASSETMAP.xml name, ST 429-9 Annex A paths, VOLINDEX) were not checked. Packing List Size and Hash are checked under ST 429-8. | — | — |
| <span id="IMFERNO:Package/DiskChecksNotRun"></span><span id="IMFERNO/DiskChecksNotRun"></span>`IMFERNO:Package/DiskChecksNotRun` | info | Asset presence, size and hash checks and MXF header checks were not run: the package has no local directory (in-memory XML, or remote input such as s3://). Reported only when the caller did not turn the disk checks off (skipDiskChecks / --skip-disk-checks); skipHashes has nothing to skip here. | — | — |
| <span id="IMFERNO:Mxf/OpenFailed"></span><span id="IMFERNO/OpenFailed"></span>`IMFERNO:Mxf/OpenFailed` | critical | MXF file could not be opened for reading. | — | — |
| <span id="IMFERNO:Mxf/PartitionPackParseFailed"></span><span id="IMFERNO/PartitionPackParseFailed"></span>`IMFERNO:Mxf/PartitionPackParseFailed` | critical | MXF header partition pack failed to parse. | — | — |
| <span id="IMFERNO:Mxf/RegXmlConversionFailed"></span><span id="IMFERNO/RegXmlConversionFailed"></span>`IMFERNO:Mxf/RegXmlConversionFailed` | warning | MXF header metadata could not be converted to RegXML. | — | — |
| <span id="IMFERNO:Mxf/MxfHeaderUnreadable"></span><span id="IMFERNO/MxfHeaderUnreadable"></span>`IMFERNO:Mxf/MxfHeaderUnreadable` | warning | MXF file could not be parsed; it may be truncated or corrupt. | — | — |
| <span id="IMFERNO:Mxf/MxfFooterNotLocated"></span><span id="IMFERNO/MxfFooterNotLocated"></span>`IMFERNO:Mxf/MxfFooterNotLocated` | warning | The footer partition of the MXF file could not be located: the FooterPartition item and the Random Index Pack do not point at a footer partition pack, and the KLV items could not be walked from the header partition to the end of the file (malformed KLV or a read error). Whether the footer partition is present (ST 377-1 §6.2.7), whether an Open header is closed by it (§6.2.4) and its essence container batch (§7.1) and KAG size (ST 2067-5 §5.2.5) were therefore not checked, and the report is not fully validated (is_fully_validated = false). | — | — |
| <span id="IMFERNO:Mxf/EssenceContainerNotRecognised"></span><span id="IMFERNO/EssenceContainerNotRecognised"></span>`IMFERNO:Mxf/EssenceContainerNotRecognised` | warning | An essence container label in the header partition pack of an MXF file is neither an MXF Generic Container label (060e2b34.0401010x.0d010301.02..., ST 379-2 Table 4) nor an essence container label that an IMF plug-in specification prescribes for its Generic Container mapping (ST 2067-202 ISXD), nor another container kind under the SMPTE essence container node. Whether the essence of the file is wrapped in the MXF Generic Container (ST 2067-5 §5.1.2) was therefore not checked, and the report is not fully validated (is_fully_validated = false). | — | — |
| <span id="IMFERNO:Mxf/EncryptionNotFullyValidated"></span><span id="IMFERNO/EncryptionNotFullyValidated"></span>`IMFERNO:Mxf/EncryptionNotFullyValidated` | warning | An MXF Track File holds encrypted triplets, but its header metadata as imferno converted it shows no Cryptographic Context and no Descriptive Metadata segment (DMSegment / DescriptiveMarker) or Cryptographic Framework at all, so the chain that carries the Cryptographic Context may not have been converted. Whether the Cryptographic Context is present (ST 429-6 §5), its cipher and MIC algorithms (§6.5, §6.6) and the Cryptographic Context Links of the triplets (§7.3, §8.1) were therefore not checked. When the Descriptive Metadata is present and holds no Cryptographic Context, ST429-6/CryptographicContextMissing is reported instead. The report is not fully validated (is_fully_validated = false). | — | — |
| <span id="IMFERNO:Mxf/EssenceContainersDetected"></span><span id="IMFERNO/EssenceContainersDetected"></span>`IMFERNO:Mxf/EssenceContainersDetected` | info | Informational trace of how many essence containers the MXF declares. | — | — |
| <span id="IMFERNO:General/IoError"></span><span id="IMFERNO/IoError"></span>`IMFERNO:General/IoError` | error | An I/O error prevented the asset from being read. | — | — |
| <span id="IMFERNO:Package/UnreferencedAsset"></span><span id="IMFERNO/UnreferencedAsset"></span>`IMFERNO:Package/UnreferencedAsset` | info | Asset is present in the AssetMap but not referenced by any CPL Virtual Track and has no SCM declaration. Likely a sidecar essence without an SCM. | — | — |
| <span id="IMFERNO:Package/UnlistedEssence"></span><span id="IMFERNO/UnlistedEssence"></span>`IMFERNO:Package/UnlistedEssence` | info | File is present in the package directory but not listed in the AssetMap. The file is invisible to any conforming IMF reader. | — | — |
| <span id="IMFERNO:Package/ParseError"></span><span id="IMFERNO/ParseError"></span>`IMFERNO:Package/ParseError` | critical | IMF package failed to parse due to a structural error. Nothing was validated, so the report is not fully validated (is_fully_validated = false), also when the rules turn this finding off. | — | — |
| <span id="IMFERNO:Package/PklParseError"></span><span id="IMFERNO/PklParseError"></span>`IMFERNO:Package/PklParseError` | error | A Packing List referenced by the AssetMap could not be parsed. It was not validated, so the report is not fully validated (is_fully_validated = false), also when the rules turn this finding off. | — | — |
| <span id="IMFERNO:Package/XmlAssetParseError"></span><span id="IMFERNO/XmlAssetParseError"></span>`IMFERNO:Package/XmlAssetParseError` | warning | An XML asset could not be parsed as CPL, OPL, or SCM. It was not validated, so the report is not fully validated (is_fully_validated = false), also when the rules turn this finding off. | — | — |
| <span id="IMFERNO:Package/CplUnparseable"></span><span id="IMFERNO/CplUnparseable"></span>`IMFERNO:Package/CplUnparseable` | warning | A Composition Playlist could not be read, so its ST 2067-3, Core Constraints and application rules were not checked. Violations found by the schema pass on its text are reported separately as Errors. The report is not fully validated (is_fully_validated = false), also when the rules turn this finding off. | — | — |
| <span id="IMFERNO:Package/XmlReadError"></span><span id="IMFERNO/XmlReadError"></span>`IMFERNO:Package/XmlReadError` | warning | An XML file could not be read from disk. | — | — |
| <span id="IMFERNO:Package/ReadDirError"></span><span id="IMFERNO/ReadDirError"></span>`IMFERNO:Package/ReadDirError` | info | Could not scan the package directory. | — | — |
| <span id="IMFERNO:Package/DirEntryError"></span><span id="IMFERNO/DirEntryError"></span>`IMFERNO:Package/DirEntryError` | info | Could not read a directory entry while scanning for unlisted essences. | — | — |
| <span id="IMFERNO:Package/PathTraversal"></span><span id="IMFERNO/PathTraversal"></span>`IMFERNO:Package/PathTraversal` | error | An asset chunk path attempts to escape the package root directory (path traversal): lexically, or through a symbolic link whose target is outside the root. Such an asset is not read. | [ST 2067-2:2016 §L.3&nbsp;#4](/reference/requirements/st2067-2#req-2016-L.3-4), [ST 2067-2:2020 §K.3&nbsp;#4](/reference/requirements/st2067-2#req-2020-K.3-4), [ST 429-9:2014 §A.2&nbsp;#4](/reference/requirements/st429-9#req-2014-A.2-4) | — |
| <span id="IMFERNO:Package/ApplicationProfileNotValidated"></span><span id="IMFERNO/ApplicationProfileNotValidated"></span>`IMFERNO:Package/ApplicationProfileNotValidated` | warning | Application-profile validation was not performed for the CPL: ApplicationIdentification is absent or lists URIs imferno has no validator for. | — | — |
| <span id="IMFERNO:Cpl/ApplicationNotFullyValidated"></span><span id="IMFERNO/ApplicationNotFullyValidated"></span>`IMFERNO:Cpl/ApplicationNotFullyValidated` | warning | The CPL's Application was validated on what the CPL shows (ApplicationIdentification, the essence descriptors and the composition) and, when they are in the package, on the Track Files, but some of its requirements were not checked. For Application #5 (ST 2067-50), when the Image Track Files were not read: the ACES images (ST 2065-4 image layout and the ST 2065-5 homogeneity, wrapping and partition rules), the Target Frames (Annexes B and C, the Ancillary Resource partitions and IDs) and the descriptor values derived from the ACES image headers; when they were read, the picture element keys, the image sizes and the Target Frame partitions, count, format and TIFF and PNG constraints are checked, and the notice names what is still not: the ACES image content and the values derived from it, the ST 429-5 wrapping and SHA-1 derived IDs of the Target Frames, and the values the CPL alone does not show. For Application #2E (ST 2067-21) it is the mastering display items when the CPL XML cannot be read to its end. The notice names them; the report is not fully validated (is_fully_validated = false), and is_compliant is unaffected because nothing is known to be wrong. | — | — |
| <span id="IMFERNO:Package/SignatureNotValidated"></span><span id="IMFERNO/SignatureNotValidated"></span>`IMFERNO:Package/SignatureNotValidated` | warning | The Signer and Signature of a Packing List, Composition Playlist or Sidecar Composition Map were not checked, or the signature was not verified in full. Either elements of the document nest deeper than 256 levels and imferno stops reading there, so the ST 429-8 §5.9/§5.10 checks of a Packing List or the ST 2067-2 §6.9 and ST 2067-3 §6.1.17 checks of a CPL did not run; or part of the signature could not be verified: an algorithm imferno does not verify (it verifies Canonical XML 1.0, SHA-1 and SHA-256 digests, RSA-SHA256 and RSA-SHA1 signatures), a certificate that cannot be read or has no RSA key, or a document that cannot be canonicalized (an internal DTD subset, an entity other than the predefined ones). The detail says what was skipped. The report is not fully validated (is_fully_validated = false), and is_compliant is unaffected because nothing is known to be wrong. | — | — |
| <span id="IMFERNO:Engine/RuleNotInEdition"></span><span id="IMFERNO/RuleNotInEdition"></span>`IMFERNO:Engine/RuleNotInEdition` | warning | Internal: a check reported a rule against an edition whose table row says the edition does not contain it. The finding was dropped; please report this as an imferno bug. | — | — |

## XML Schema validation

Test packages: 0 of 55 rules have a test package (counted per edition).

### NoSchema rules

| Rule | Severity | Reports | Requirements | Test package |
|---|---|---|---|---|
| <span id="XSD:NoSchema/NotValidated"></span><span id="XSD/NotValidated"></span>`XSD:NoSchema/NotValidated` | info | XSD validation was skipped: no vendored schema covers this document's namespace. | — | — |

### custom rules

| Rule | Severity | Reports | Requirements | Test package |
|---|---|---|---|---|
| <span id="XSD:custom/ElementMissing"></span><span id="XSD/ElementMissing"></span>`XSD:custom/ElementMissing` | error | A required element is absent (XSD minOccurs violated). | — | — |
| <span id="XSD:custom/UnexpectedElement"></span><span id="XSD/UnexpectedElement"></span>`XSD:custom/UnexpectedElement` | error | An element appears outside its declared content model. | — | — |
| <span id="XSD:custom/PatternInvalid"></span><span id="XSD/PatternInvalid"></span>`XSD:custom/PatternInvalid` | error | A value violates an xs:pattern facet on its type. | — | — |
| <span id="XSD:custom/TypeInvalid"></span><span id="XSD/TypeInvalid"></span>`XSD:custom/TypeInvalid` | error | A value violates its declared XSD type (built-in or restriction). | — | — |
| <span id="XSD:custom/SchemaConstraintFailed"></span><span id="XSD/SchemaConstraintFailed"></span>`XSD:custom/SchemaConstraintFailed` | error | An XSD constraint failed; see message for details. | — | — |
| <span id="XSD:custom/ValidationAborted"></span><span id="XSD/ValidationAborted"></span>`XSD:custom/ValidationAborted` | critical | XSD validation aborted: the schema or the document failed to parse, or the schema could not be compiled. | — | — |

### AM-2014 rules

| Rule | Severity | Reports | Requirements | Test package |
|---|---|---|---|---|
| <span id="XSD:AM-2014:11/ElementMissing"></span>`XSD:AM-2014:11/ElementMissing` | error | A required element is absent (XSD minOccurs violated). | — | — |
| <span id="XSD:AM-2014:11/UnexpectedElement"></span>`XSD:AM-2014:11/UnexpectedElement` | error | An element appears outside its declared content model. | — | — |
| <span id="XSD:AM-2014:11/PatternInvalid"></span>`XSD:AM-2014:11/PatternInvalid` | error | A value violates an xs:pattern facet on its type. | — | — |
| <span id="XSD:AM-2014:11/TypeInvalid"></span>`XSD:AM-2014:11/TypeInvalid` | error | A value violates its declared XSD type (built-in or restriction). | — | — |
| <span id="XSD:AM-2014:11/SchemaConstraintFailed"></span>`XSD:AM-2014:11/SchemaConstraintFailed` | error | An XSD constraint failed; see message for details. | — | — |
| <span id="XSD:AM-2014:11/ValidationAborted"></span>`XSD:AM-2014:11/ValidationAborted` | critical | XSD validation aborted: the schema or the document failed to parse, or the schema could not be compiled. | — | — |

### OPL-2014 rules

| Rule | Severity | Reports | Requirements | Test package |
|---|---|---|---|---|
| <span id="XSD:OPL-2014:4.2/ElementMissing"></span>`XSD:OPL-2014:4.2/ElementMissing` | error | A required element is absent (XSD minOccurs violated). | — | — |
| <span id="XSD:OPL-2014:4.2/UnexpectedElement"></span>`XSD:OPL-2014:4.2/UnexpectedElement` | error | An element appears outside its declared content model. | — | — |
| <span id="XSD:OPL-2014:4.2/PatternInvalid"></span>`XSD:OPL-2014:4.2/PatternInvalid` | error | A value violates an xs:pattern facet on its type. | — | — |
| <span id="XSD:OPL-2014:4.2/TypeInvalid"></span>`XSD:OPL-2014:4.2/TypeInvalid` | error | A value violates its declared XSD type (built-in or restriction). | — | — |
| <span id="XSD:OPL-2014:4.2/SchemaConstraintFailed"></span>`XSD:OPL-2014:4.2/SchemaConstraintFailed` | error | An XSD constraint failed; see message for details. | — | — |
| <span id="XSD:OPL-2014:4.2/ValidationAborted"></span>`XSD:OPL-2014:4.2/ValidationAborted` | critical | XSD validation aborted: the schema or the document failed to parse, or the schema could not be compiled. | — | — |

### SCM-2018 rules

| Rule | Severity | Reports | Requirements | Test package |
|---|---|---|---|---|
| <span id="XSD:SCM-2018:6.2/ElementMissing"></span>`XSD:SCM-2018:6.2/ElementMissing` | error | A required element is absent (XSD minOccurs violated). | — | — |
| <span id="XSD:SCM-2018:6.2/UnexpectedElement"></span>`XSD:SCM-2018:6.2/UnexpectedElement` | error | An element appears outside its declared content model. | — | — |
| <span id="XSD:SCM-2018:6.2/PatternInvalid"></span>`XSD:SCM-2018:6.2/PatternInvalid` | error | A value violates an xs:pattern facet on its type. | — | — |
| <span id="XSD:SCM-2018:6.2/TypeInvalid"></span>`XSD:SCM-2018:6.2/TypeInvalid` | error | A value violates its declared XSD type (built-in or restriction). | — | — |
| <span id="XSD:SCM-2018:6.2/SchemaConstraintFailed"></span>`XSD:SCM-2018:6.2/SchemaConstraintFailed` | error | An XSD constraint failed; see message for details. | — | — |
| <span id="XSD:SCM-2018:6.2/ValidationAborted"></span>`XSD:SCM-2018:6.2/ValidationAborted` | critical | XSD validation aborted: the schema or the document failed to parse, or the schema could not be compiled. | — | — |

### DCI-PKL-2007 rules

| Rule | Severity | Reports | Requirements | Test package |
|---|---|---|---|---|
| <span id="XSD:DCI-PKL-2007:7/ElementMissing"></span>`XSD:DCI-PKL-2007:7/ElementMissing` | error | A required element is absent (XSD minOccurs violated). | — | — |
| <span id="XSD:DCI-PKL-2007:7/UnexpectedElement"></span>`XSD:DCI-PKL-2007:7/UnexpectedElement` | error | An element appears outside its declared content model. | — | — |
| <span id="XSD:DCI-PKL-2007:7/PatternInvalid"></span>`XSD:DCI-PKL-2007:7/PatternInvalid` | error | A value violates an xs:pattern facet on its type. | — | — |
| <span id="XSD:DCI-PKL-2007:7/TypeInvalid"></span>`XSD:DCI-PKL-2007:7/TypeInvalid` | error | A value violates its declared XSD type (built-in or restriction). | — | — |
| <span id="XSD:DCI-PKL-2007:7/SchemaConstraintFailed"></span>`XSD:DCI-PKL-2007:7/SchemaConstraintFailed` | error | An XSD constraint failed; see message for details. | — | — |
| <span id="XSD:DCI-PKL-2007:7/ValidationAborted"></span>`XSD:DCI-PKL-2007:7/ValidationAborted` | critical | XSD validation aborted: the schema or the document failed to parse, or the schema could not be compiled. | — | — |

### PKL-2016 rules

| Rule | Severity | Reports | Requirements | Test package |
|---|---|---|---|---|
| <span id="XSD:PKL-2016:K/ElementMissing"></span>`XSD:PKL-2016:K/ElementMissing` | error | A required element is absent (XSD minOccurs violated). | — | — |
| <span id="XSD:PKL-2016:K/UnexpectedElement"></span>`XSD:PKL-2016:K/UnexpectedElement` | error | An element appears outside its declared content model. | — | — |
| <span id="XSD:PKL-2016:K/PatternInvalid"></span>`XSD:PKL-2016:K/PatternInvalid` | error | A value violates an xs:pattern facet on its type. | — | — |
| <span id="XSD:PKL-2016:K/TypeInvalid"></span>`XSD:PKL-2016:K/TypeInvalid` | error | A value violates its declared XSD type (built-in or restriction). | — | — |
| <span id="XSD:PKL-2016:K/SchemaConstraintFailed"></span>`XSD:PKL-2016:K/SchemaConstraintFailed` | error | An XSD constraint failed; see message for details. | — | — |
| <span id="XSD:PKL-2016:K/ValidationAborted"></span>`XSD:PKL-2016:K/ValidationAborted` | critical | XSD validation aborted: the schema or the document failed to parse, or the schema could not be compiled. | — | — |

### CPL-2020 rules

| Rule | Severity | Reports | Requirements | Test package |
|---|---|---|---|---|
| <span id="XSD:CPL-2020:5.1/ElementMissing"></span>`XSD:CPL-2020:5.1/ElementMissing` | error | A required element is absent (XSD minOccurs violated). | — | — |
| <span id="XSD:CPL-2020:5.1/UnexpectedElement"></span>`XSD:CPL-2020:5.1/UnexpectedElement` | error | An element appears outside its declared content model. | — | — |
| <span id="XSD:CPL-2020:5.1/PatternInvalid"></span>`XSD:CPL-2020:5.1/PatternInvalid` | error | A value violates an xs:pattern facet on its type. | — | — |
| <span id="XSD:CPL-2020:5.1/TypeInvalid"></span>`XSD:CPL-2020:5.1/TypeInvalid` | error | A value violates its declared XSD type (built-in or restriction). | — | — |
| <span id="XSD:CPL-2020:5.1/SchemaConstraintFailed"></span>`XSD:CPL-2020:5.1/SchemaConstraintFailed` | error | An XSD constraint failed; see message for details. | — | — |
| <span id="XSD:CPL-2020:5.1/ValidationAborted"></span>`XSD:CPL-2020:5.1/ValidationAborted` | critical | XSD validation aborted: the schema or the document failed to parse, or the schema could not be compiled. | — | — |

### CPL-2016 rules

| Rule | Severity | Reports | Requirements | Test package |
|---|---|---|---|---|
| <span id="XSD:CPL-2016:5.1/ElementMissing"></span>`XSD:CPL-2016:5.1/ElementMissing` | error | A required element is absent (XSD minOccurs violated). | — | — |
| <span id="XSD:CPL-2016:5.1/UnexpectedElement"></span>`XSD:CPL-2016:5.1/UnexpectedElement` | error | An element appears outside its declared content model. | — | — |
| <span id="XSD:CPL-2016:5.1/PatternInvalid"></span>`XSD:CPL-2016:5.1/PatternInvalid` | error | A value violates an xs:pattern facet on its type. | — | — |
| <span id="XSD:CPL-2016:5.1/TypeInvalid"></span>`XSD:CPL-2016:5.1/TypeInvalid` | error | A value violates its declared XSD type (built-in or restriction). | — | — |
| <span id="XSD:CPL-2016:5.1/SchemaConstraintFailed"></span>`XSD:CPL-2016:5.1/SchemaConstraintFailed` | error | An XSD constraint failed; see message for details. | — | — |
| <span id="XSD:CPL-2016:5.1/ValidationAborted"></span>`XSD:CPL-2016:5.1/ValidationAborted` | critical | XSD validation aborted: the schema or the document failed to parse, or the schema could not be compiled. | — | — |

### CPL-2013 rules

| Rule | Severity | Reports | Requirements | Test package |
|---|---|---|---|---|
| <span id="XSD:CPL-2013:5.1/ElementMissing"></span>`XSD:CPL-2013:5.1/ElementMissing` | error | A required element is absent (XSD minOccurs violated). | — | — |
| <span id="XSD:CPL-2013:5.1/UnexpectedElement"></span>`XSD:CPL-2013:5.1/UnexpectedElement` | error | An element appears outside its declared content model. | — | — |
| <span id="XSD:CPL-2013:5.1/PatternInvalid"></span>`XSD:CPL-2013:5.1/PatternInvalid` | error | A value violates an xs:pattern facet on its type. | — | — |
| <span id="XSD:CPL-2013:5.1/TypeInvalid"></span>`XSD:CPL-2013:5.1/TypeInvalid` | error | A value violates its declared XSD type (built-in or restriction). | — | — |
| <span id="XSD:CPL-2013:5.1/SchemaConstraintFailed"></span>`XSD:CPL-2013:5.1/SchemaConstraintFailed` | error | An XSD constraint failed; see message for details. | — | — |
| <span id="XSD:CPL-2013:5.1/ValidationAborted"></span>`XSD:CPL-2013:5.1/ValidationAborted` | critical | XSD validation aborted: the schema or the document failed to parse, or the schema could not be compiled. | — | — |
