> For AI agents: the complete documentation index is available at /imferno/pr-302/llms.txt, the full documentation bundle is available at /imferno/pr-302/llms-full.txt.

# imferno checks

Rules that belong to no single SMPTE standard. imferno's own checks (`IMFERNO`
codes) say what it could not validate, or which edition it applied and why. The
schema rules (`XSD` codes) report a document that does not conform to the XML
schema of its standard; the code names the schema. Each rule has the severity it
has unless [configured](/imferno/pr-302/guide/config.md) otherwise. [Rule Codes](/imferno/pr-302/reference/codes.md)
lists every code of every standard.

## imferno engine

Test packages: 0 of 50 rules have a test package (counted per edition).

| Rule | Severity | Reports | Requirements | Test package |
| --- | --- | --- | --- | --- |
| `IMFERNO:Package/MultiVolumePackage` | info |  |  | — |
| `IMFERNO:Package/VolumesNotGiven` | info |  |  | — |
| `IMFERNO:Package/VolumeSetInconsistent` | warning |  |  | — |
| `IMFERNO:Package/ChunksNotJoined` | warning |  |  | — |
| `IMFERNO:Cpl/ExtensionSequenceNotValidated` | warning |  |  | — |
| `IMFERNO:Cpl/MarkerLabelScopeNotValidated` | warning |  |  | — |
| `IMFERNO:Package/OplNotFullyValidated` | warning |  |  | — |
| `IMFERNO:Cpl/SequenceListUnreadable` | warning |  |  | — |
| `IMFERNO:Mxf/TrackFileIdentityNotValidated` | warning |  |  | — |
| `IMFERNO:Package/SupplementalTrackFilesNotValidated` | info |  |  | — |
| `IMFERNO:Package/EditionAssumed` | info |  |  | — |
| `IMFERNO:Package/EditionConflict` | warning |  |  | — |
| `IMFERNO:Package/EditionPinned` | info |  |  | — |
| `IMFERNO:Package/PinNotApplied` | warning |  |  | — |
| `IMFERNO:Package/DeliveryNotChecked` | info |  |  | — |
| `IMFERNO:Package/DiskChecksNotRun` | info |  |  | — |
| `IMFERNO:Package/PackageChecksNotRun` | info |  |  | — |
| `IMFERNO:Package/DocumentTypeMismatch` | error |  |  | — |
| `IMFERNO:Mxf/EssenceChecksNotRun` | info |  |  | — |
| `IMFERNO:Mxf/OpenFailed` | critical |  |  | — |
| `IMFERNO:Mxf/PartitionPackParseFailed` | critical |  |  | — |
| `IMFERNO:Mxf/RegXmlConversionFailed` | warning |  |  | — |
| `IMFERNO:Mxf/MxfHeaderUnreadable` | warning |  |  | — |
| `IMFERNO:Mxf/MxfFooterNotLocated` | warning |  |  | — |
| `IMFERNO:Mxf/EssenceContainerNotRecognised` | warning |  |  | — |
| `IMFERNO:Mxf/EncryptionNotFullyValidated` | warning |  |  | — |
| `IMFERNO:Package/EncryptedEssenceNotChecked` | info |  |  | — |
| `IMFERNO:Mxf/CodestreamNotChecked` | info |  |  | — |
| `IMFERNO:Mxf/IabFramesNotChecked` | info |  |  | — |
| `IMFERNO:Mxf/TimedTextTimingNotChecked` | info |  |  | — |
| `IMFERNO:Mxf/TimedTextDocumentNotChecked` | info |  |  | — |
| `IMFERNO:Mxf/TimedTextImageNotRead` | info |  |  | — |
| `IMFERNO:Mxf/TimedTextImageMissing` | warning |  |  | — |
| `IMFERNO:Mxf/TimedTextImscVersionAssumed` | info |  |  | — |
| `IMFERNO:Mxf/EssenceContainersDetected` | info |  |  | — |
| `IMFERNO:General/IoError` | error |  |  | — |
| `IMFERNO:Package/UnreferencedAsset` | info |  |  | — |
| `IMFERNO:Package/UnlistedEssence` | info |  |  | — |
| `IMFERNO:Package/ParseError` | critical |  |  | — |
| `IMFERNO:Package/PklParseError` | error |  |  | — |
| `IMFERNO:Package/XmlAssetParseError` | warning |  |  | — |
| `IMFERNO:Package/CplUnparseable` | warning |  |  | — |
| `IMFERNO:Package/XmlReadError` | warning |  |  | — |
| `IMFERNO:Package/ReadDirError` | info |  |  | — |
| `IMFERNO:Package/DirEntryError` | info |  |  | — |
| `IMFERNO:Package/PathTraversal` | error |  |  | — |
| `IMFERNO:Package/ApplicationProfileNotValidated` | warning |  |  | — |
| `IMFERNO:Cpl/ApplicationNotFullyValidated` | warning |  |  | — |
| `IMFERNO:Package/SignatureNotValidated` | warning |  |  | — |
| `IMFERNO:Engine/RuleNotInEdition` | warning |  |  | — |



## XML Schema validation

Test packages: 0 of 55 rules have a test package (counted per edition).

### [#](#noschema-rules)NoSchema rules

| Rule | Severity | Reports | Requirements | Test package |
| --- | --- | --- | --- | --- |
| `XSD:NoSchema/NotValidated` | info |  |  | — |

### [#](#custom-rules)custom rules

| Rule | Severity | Reports | Requirements | Test package |
| --- | --- | --- | --- | --- |
| `XSD:custom/ElementMissing` | error |  |  | — |
| `XSD:custom/UnexpectedElement` | error |  |  | — |
| `XSD:custom/PatternInvalid` | error |  |  | — |
| `XSD:custom/TypeInvalid` | error |  |  | — |
| `XSD:custom/SchemaConstraintFailed` | error |  |  | — |
| `XSD:custom/ValidationAborted` | critical |  |  | — |

### [#](#am-2014-rules)AM-2014 rules

| Rule | Severity | Reports | Requirements | Test package |
| --- | --- | --- | --- | --- |
| `XSD:AM-2014:11/ElementMissing` | error |  |  | — |
| `XSD:AM-2014:11/UnexpectedElement` | error |  |  | — |
| `XSD:AM-2014:11/PatternInvalid` | error |  |  | — |
| `XSD:AM-2014:11/TypeInvalid` | error |  |  | — |
| `XSD:AM-2014:11/SchemaConstraintFailed` | error |  |  | — |
| `XSD:AM-2014:11/ValidationAborted` | critical |  |  | — |

### [#](#opl-2014-rules)OPL-2014 rules

| Rule | Severity | Reports | Requirements | Test package |
| --- | --- | --- | --- | --- |
| `XSD:OPL-2014:4.2/ElementMissing` | error |  |  | — |
| `XSD:OPL-2014:4.2/UnexpectedElement` | error |  |  | — |
| `XSD:OPL-2014:4.2/PatternInvalid` | error |  |  | — |
| `XSD:OPL-2014:4.2/TypeInvalid` | error |  |  | — |
| `XSD:OPL-2014:4.2/SchemaConstraintFailed` | error |  |  | — |
| `XSD:OPL-2014:4.2/ValidationAborted` | critical |  |  | — |

### [#](#scm-2018-rules)SCM-2018 rules

| Rule | Severity | Reports | Requirements | Test package |
| --- | --- | --- | --- | --- |
| `XSD:SCM-2018:6.2/ElementMissing` | error |  |  | — |
| `XSD:SCM-2018:6.2/UnexpectedElement` | error |  |  | — |
| `XSD:SCM-2018:6.2/PatternInvalid` | error |  |  | — |
| `XSD:SCM-2018:6.2/TypeInvalid` | error |  |  | — |
| `XSD:SCM-2018:6.2/SchemaConstraintFailed` | error |  |  | — |
| `XSD:SCM-2018:6.2/ValidationAborted` | critical |  |  | — |

### [#](#dci-pkl-2007-rules)DCI-PKL-2007 rules

| Rule | Severity | Reports | Requirements | Test package |
| --- | --- | --- | --- | --- |
| `XSD:DCI-PKL-2007:7/ElementMissing` | error |  |  | — |
| `XSD:DCI-PKL-2007:7/UnexpectedElement` | error |  |  | — |
| `XSD:DCI-PKL-2007:7/PatternInvalid` | error |  |  | — |
| `XSD:DCI-PKL-2007:7/TypeInvalid` | error |  |  | — |
| `XSD:DCI-PKL-2007:7/SchemaConstraintFailed` | error |  |  | — |
| `XSD:DCI-PKL-2007:7/ValidationAborted` | critical |  |  | — |

### [#](#pkl-2016-rules)PKL-2016 rules

| Rule | Severity | Reports | Requirements | Test package |
| --- | --- | --- | --- | --- |
| `XSD:PKL-2016:K/ElementMissing` | error |  |  | — |
| `XSD:PKL-2016:K/UnexpectedElement` | error |  |  | — |
| `XSD:PKL-2016:K/PatternInvalid` | error |  |  | — |
| `XSD:PKL-2016:K/TypeInvalid` | error |  |  | — |
| `XSD:PKL-2016:K/SchemaConstraintFailed` | error |  |  | — |
| `XSD:PKL-2016:K/ValidationAborted` | critical |  |  | — |

### [#](#cpl-2020-rules)CPL-2020 rules

| Rule | Severity | Reports | Requirements | Test package |
| --- | --- | --- | --- | --- |
| `XSD:CPL-2020:5.1/ElementMissing` | error |  |  | — |
| `XSD:CPL-2020:5.1/UnexpectedElement` | error |  |  | — |
| `XSD:CPL-2020:5.1/PatternInvalid` | error |  |  | — |
| `XSD:CPL-2020:5.1/TypeInvalid` | error |  |  | — |
| `XSD:CPL-2020:5.1/SchemaConstraintFailed` | error |  |  | — |
| `XSD:CPL-2020:5.1/ValidationAborted` | critical |  |  | — |

### [#](#cpl-2016-rules)CPL-2016 rules

| Rule | Severity | Reports | Requirements | Test package |
| --- | --- | --- | --- | --- |
| `XSD:CPL-2016:5.1/ElementMissing` | error |  |  | — |
| `XSD:CPL-2016:5.1/UnexpectedElement` | error |  |  | — |
| `XSD:CPL-2016:5.1/PatternInvalid` | error |  |  | — |
| `XSD:CPL-2016:5.1/TypeInvalid` | error |  |  | — |
| `XSD:CPL-2016:5.1/SchemaConstraintFailed` | error |  |  | — |
| `XSD:CPL-2016:5.1/ValidationAborted` | critical |  |  | — |

### [#](#cpl-2013-rules)CPL-2013 rules

| Rule | Severity | Reports | Requirements | Test package |
| --- | --- | --- | --- | --- |
| `XSD:CPL-2013:5.1/ElementMissing` | error |  |  | — |
| `XSD:CPL-2013:5.1/UnexpectedElement` | error |  |  | — |
| `XSD:CPL-2013:5.1/PatternInvalid` | error |  |  | — |
| `XSD:CPL-2013:5.1/TypeInvalid` | error |  |  | — |
| `XSD:CPL-2013:5.1/SchemaConstraintFailed` | error |  |  | — |
| `XSD:CPL-2013:5.1/ValidationAborted` | critical |  |  | — |

