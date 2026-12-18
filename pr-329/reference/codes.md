> For AI agents: the complete documentation index is available at /imferno/pr-329/llms.txt, the full documentation bundle is available at /imferno/pr-329/llms-full.txt.

# All rule codes

Every finding names the rule it reports and the edition of the spec that was
applied, as a code like `ST2067-3:2016:7.2/SegmentDuration`. Find the code
below; it links to the rule on its standard's page, with what it reports, its
interpretation and the requirements it checks. Use the rule ids and codes to
[configure rule severity](/imferno/pr-329/guide/config.md).

## Code format

```
<SPEC>:<EDITION>:<CLAUSE>/<Name>
```

| Part | Meaning |
| - | - |
| `SPEC` | SMPTE document, e.g. `ST2067-2`, `ST429-9`. `IMFERNO` for engine checks with no SMPTE source; `XSD` for schema validation. |
| `EDITION` | The edition of the spec that was **applied** (`2013`, `2016`, `2020`, …). For `XSD` the schema used (`CPL-2016`); omitted for `IMFERNO`. |
| `CLAUSE` | Clause of that edition the rule comes from (`7.2.2`, `A.2`). For `IMFERNO` a group (`Package`, `Mxf`). |
| `Name` | The rule's name, unique within the spec. |

Each rule has a stable **rule id** `SPEC/Name` (e.g. `ST2067-3/SegmentDuration`)
that does not change when a clause is corrected. Below, one row per code: the
severity is the default of that edition.

## SMPTE ST 377-1 — MXF File Format

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST377-1:2011:6.1.1/NotMxf`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:6.1.1/NotMxf) | error |  |
| [`ST377-1:2011-Am1-Am2:6.1.1/NotMxf`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.1.1/NotMxf) | error |  |
| [`ST377-1:2019:6.1.1/NotMxf`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.1.1/NotMxf) | error |  |
| [`ST377-1:2011:7.1/NoEssenceContainers`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/NoEssenceContainers) | warning |  |
| [`ST377-1:2011-Am1-Am2:7.1/NoEssenceContainers`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/NoEssenceContainers) | warning |  |
| [`ST377-1:2019:7.1/NoEssenceContainers`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/NoEssenceContainers) | warning |  |
| [`ST377-1:2011:6.2.5/NonHeaderFirstPartition`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:6.2.5/NonHeaderFirstPartition) | error |  |
| [`ST377-1:2011-Am1-Am2:6.2.5/NonHeaderFirstPartition`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.2.5/NonHeaderFirstPartition) | error |  |
| [`ST377-1:2019:6.2.5/NonHeaderFirstPartition`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.2.5/NonHeaderFirstPartition) | error |  |
| [`ST377-1:2011:6.2.4/HeaderPartitionOpen`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:6.2.4/HeaderPartitionOpen) | warning |  |
| [`ST377-1:2011-Am1-Am2:6.2.4/HeaderPartitionOpen`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.2.4/HeaderPartitionOpen) | warning |  |
| [`ST377-1:2019:6.2.4/HeaderPartitionOpen`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.2.4/HeaderPartitionOpen) | warning |  |
| [`ST377-1:2011:6.1.1/MissingHeaderMetadata`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:6.1.1/MissingHeaderMetadata) | error |  |
| [`ST377-1:2011-Am1-Am2:6.1.1/MissingHeaderMetadata`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.1.1/MissingHeaderMetadata) | error |  |
| [`ST377-1:2019:6.1.1/MissingHeaderMetadata`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.1.1/MissingHeaderMetadata) | error |  |
| [`ST377-1:2011:B.8/StructuralComponentDurationMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:B.8/StructuralComponentDurationMissing) | error |  |
| [`ST377-1:2011-Am1-Am2:B.8/StructuralComponentDurationMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:B.8/StructuralComponentDurationMissing) | error |  |
| [`ST377-1:2019:B.8/StructuralComponentDurationMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:B.8/StructuralComponentDurationMissing) | error |  |
| [`ST377-1:2011:F.2/FileDescriptorEssenceContainerMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:F.2/FileDescriptorEssenceContainerMissing) | error |  |
| [`ST377-1:2011-Am1-Am2:F.2/FileDescriptorEssenceContainerMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:F.2/FileDescriptorEssenceContainerMissing) | error |  |
| [`ST377-1:2019:F.2/FileDescriptorEssenceContainerMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:F.2/FileDescriptorEssenceContainerMissing) | error |  |
| [`ST377-1:2011:A.2/PrefaceEssenceContainersIncomplete`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:A.2/PrefaceEssenceContainersIncomplete) | error |  |
| [`ST377-1:2011-Am1-Am2:A.2/PrefaceEssenceContainersIncomplete`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:A.2/PrefaceEssenceContainersIncomplete) | error |  |
| [`ST377-1:2019:A.2/PrefaceEssenceContainersIncomplete`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:A.2/PrefaceEssenceContainersIncomplete) | error |  |
| [`ST377-1:2011:7.1/PartitionEssenceContainersIncomplete`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/PartitionEssenceContainersIncomplete) | error |  |
| [`ST377-1:2011-Am1-Am2:7.1/PartitionEssenceContainersIncomplete`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/PartitionEssenceContainersIncomplete) | error |  |
| [`ST377-1:2019:7.1/PartitionEssenceContainersIncomplete`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/PartitionEssenceContainersIncomplete) | error |  |
| [`ST377-1:2011:7.1/OpenPartitionEssenceContainersIncomplete`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/OpenPartitionEssenceContainersIncomplete) | warning |  |
| [`ST377-1:2011-Am1-Am2:7.1/OpenPartitionEssenceContainersIncomplete`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/OpenPartitionEssenceContainersIncomplete) | warning |  |
| [`ST377-1:2019:7.1/OpenPartitionEssenceContainersIncomplete`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/OpenPartitionEssenceContainersIncomplete) | warning |  |
| [`ST377-1:2011:6.2.7/FooterPartitionMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:6.2.7/FooterPartitionMissing) | error |  |
| [`ST377-1:2011-Am1-Am2:6.2.7/FooterPartitionMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.2.7/FooterPartitionMissing) | error |  |
| [`ST377-1:2019:6.2.7/FooterPartitionMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.2.7/FooterPartitionMissing) | error |  |
| [`ST377-1:2011:6.2.1/RunInPresent`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:6.2.1/RunInPresent) | error |  |
| [`ST377-1:2011-Am1-Am2:6.2.1/RunInPresent`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.2.1/RunInPresent) | error |  |
| [`ST377-1:2019:6.2.1/RunInPresent`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.2.1/RunInPresent) | error |  |
| [`ST377-1:2011:8.3.3/OperationalPatternMarkerBit`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:8.3.3/OperationalPatternMarkerBit) | error |  |
| [`ST377-1:2011-Am1-Am2:8.3.3/OperationalPatternMarkerBit`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:8.3.3/OperationalPatternMarkerBit) | error |  |
| [`ST377-1:2019:8.3.3/OperationalPatternMarkerBit`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:8.3.3/OperationalPatternMarkerBit) | error |  |
| [`ST377-1:2011:B.9/SequenceDurationMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:B.9/SequenceDurationMismatch) | error |  |
| [`ST377-1:2011-Am1-Am2:B.9/SequenceDurationMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:B.9/SequenceDurationMismatch) | error |  |
| [`ST377-1:2019:B.9/SequenceDurationMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:B.9/SequenceDurationMismatch) | error |  |
| [`ST377-1:2011:B.8/StaticTrackComponentDuration`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:B.8/StaticTrackComponentDuration) | error |  |
| [`ST377-1:2011-Am1-Am2:B.8/StaticTrackComponentDuration`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:B.8/StaticTrackComponentDuration) | error |  |
| [`ST377-1:2019:B.8/StaticTrackComponentDuration`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:B.8/StaticTrackComponentDuration) | error |  |
| [`ST377-1:2011:B.27/StaticTrackDmComponentDuration`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:B.27/StaticTrackDmComponentDuration) | error |  |
| [`ST377-1:2011-Am1-Am2:B.27/StaticTrackDmComponentDuration`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:B.27/StaticTrackDmComponentDuration) | error |  |
| [`ST377-1:2019:B.27/StaticTrackDmComponentDuration`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:B.27/StaticTrackDmComponentDuration) | error |  |
| [`ST377-1:2011:9.1/PrimerPackNotFirst`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.1/PrimerPackNotFirst) | error |  |
| [`ST377-1:2011-Am1-Am2:9.1/PrimerPackNotFirst`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.1/PrimerPackNotFirst) | error |  |
| [`ST377-1:2019:9.1/PrimerPackNotFirst`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.1/PrimerPackNotFirst) | error |  |
| [`ST377-1:2011:9.5.1/PrefaceNotRoot`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.5.1/PrefaceNotRoot) | error |  |
| [`ST377-1:2011-Am1-Am2:9.5.1/PrefaceNotRoot`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.5.1/PrefaceNotRoot) | error |  |
| [`ST377-1:2019:9.5.1/PrefaceNotRoot`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.5.1/PrefaceNotRoot) | error |  |
| [`ST377-1:2011:A.2/ContentStorageMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:A.2/ContentStorageMissing) | error |  |
| [`ST377-1:2011-Am1-Am2:A.2/ContentStorageMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:A.2/ContentStorageMissing) | error |  |
| [`ST377-1:2019:A.2/ContentStorageMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:A.2/ContentStorageMissing) | error |  |
| [`ST377-1:2011:9.5.1/ContentStorageNotSingle`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.5.1/ContentStorageNotSingle) | error |  |
| [`ST377-1:2011-Am1-Am2:9.5.1/ContentStorageNotSingle`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.5.1/ContentStorageNotSingle) | error |  |
| [`ST377-1:2019:9.5.1/ContentStorageNotSingle`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.5.1/ContentStorageNotSingle) | error |  |
| [`ST377-1:2011:B.6/TrackSequenceMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:B.6/TrackSequenceMissing) | error |  |
| [`ST377-1:2011-Am1-Am2:B.6/TrackSequenceMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:B.6/TrackSequenceMissing) | error |  |
| [`ST377-1:2019:B.6/TrackSequenceMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:B.6/TrackSequenceMissing) | error |  |
| [`ST377-1:2011:9.5.4/SourcePackageDescriptorMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.5.4/SourcePackageDescriptorMissing) | error |  |
| [`ST377-1:2011-Am1-Am2:9.5.4/SourcePackageDescriptorMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.5.4/SourcePackageDescriptorMissing) | error |  |
| [`ST377-1:2019:9.5.4/SourcePackageDescriptorMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.5.4/SourcePackageDescriptorMissing) | error |  |
| [`ST377-1:2011:4.1/StrongReferenceTargetMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:4.1/StrongReferenceTargetMissing) | error |  |
| [`ST377-1:2011-Am1-Am2:4.1/StrongReferenceTargetMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:4.1/StrongReferenceTargetMissing) | error |  |
| [`ST377-1:2019:4.1/StrongReferenceTargetMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:4.1/StrongReferenceTargetMissing) | error |  |
| [`ST377-1:2011:4.1/StrongReferenceTargetShared`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:4.1/StrongReferenceTargetShared) | error |  |
| [`ST377-1:2011-Am1-Am2:4.1/StrongReferenceTargetShared`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:4.1/StrongReferenceTargetShared) | error |  |
| [`ST377-1:2019:4.1/StrongReferenceTargetShared`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:4.1/StrongReferenceTargetShared) | error |  |
| [`ST377-1:2011:4.1/InFileWeakReferenceTargetMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:4.1/InFileWeakReferenceTargetMissing) | error |  |
| [`ST377-1:2011-Am1-Am2:4.1/InFileWeakReferenceTargetMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:4.1/InFileWeakReferenceTargetMissing) | error |  |
| [`ST377-1:2019:4.1/InFileWeakReferenceTargetMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:4.1/InFileWeakReferenceTargetMissing) | error |  |
| [`ST377-1:2011:4.1/InFileWeakReferenceTargetType`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:4.1/InFileWeakReferenceTargetType) | error |  |
| [`ST377-1:2011-Am1-Am2:4.1/InFileWeakReferenceTargetType`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:4.1/InFileWeakReferenceTargetType) | error |  |
| [`ST377-1:2019:4.1/InFileWeakReferenceTargetType`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:4.1/InFileWeakReferenceTargetType) | error |  |
| [`ST377-1:2011:9.5.1/SetNotReachedFromPreface`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.5.1/SetNotReachedFromPreface) | error |  |
| [`ST377-1:2011-Am1-Am2:9.5.1/SetNotReachedFromPreface`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.5.1/SetNotReachedFromPreface) | error |  |
| [`ST377-1:2019:9.5.1/SetNotReachedFromPreface`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.5.1/SetNotReachedFromPreface) | error |  |
| [`ST377-1:2011:7.1/ThisPartitionOffset`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/ThisPartitionOffset) | error |  |
| [`ST377-1:2011-Am1-Am2:7.1/ThisPartitionOffset`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/ThisPartitionOffset) | error |  |
| [`ST377-1:2019:7.1/ThisPartitionOffset`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/ThisPartitionOffset) | error |  |
| [`ST377-1:2011:7.2.2/HeaderPreviousPartitionNotZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.2.2/HeaderPreviousPartitionNotZero) | error |  |
| [`ST377-1:2011-Am1-Am2:7.2.2/HeaderPreviousPartitionNotZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.2.2/HeaderPreviousPartitionNotZero) | error |  |
| [`ST377-1:2019:7.2.2/HeaderPreviousPartitionNotZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.2.2/HeaderPreviousPartitionNotZero) | error |  |
| [`ST377-1:2011:11.2.3/IndexEditRateNotTrackEditRate`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:11.2.3/IndexEditRateNotTrackEditRate) | error |  |
| [`ST377-1:2011-Am1-Am2:11.2.3/IndexEditRateNotTrackEditRate`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:11.2.3/IndexEditRateNotTrackEditRate) | error |  |
| [`ST377-1:2019:11.2.3/IndexEditRateNotTrackEditRate`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:11.2.3/IndexEditRateNotTrackEditRate) | error |  |
| [`ST377-1:2011:7.1/PreviousPartitionOffset`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/PreviousPartitionOffset) | error |  |
| [`ST377-1:2011-Am1-Am2:7.1/PreviousPartitionOffset`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/PreviousPartitionOffset) | error |  |
| [`ST377-1:2019:7.1/PreviousPartitionOffset`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/PreviousPartitionOffset) | error |  |
| [`ST377-1:2011:12.2/RandomIndexPackOffset`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:12.2/RandomIndexPackOffset) | error |  |
| [`ST377-1:2011-Am1-Am2:12.2/RandomIndexPackOffset`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:12.2/RandomIndexPackOffset) | error |  |
| [`ST377-1:2019:12.2/RandomIndexPackOffset`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:12.2/RandomIndexPackOffset) | error |  |
| [`ST377-1:2011:12.2/RandomIndexPackIncomplete`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:12.2/RandomIndexPackIncomplete) | error |  |
| [`ST377-1:2011-Am1-Am2:12.2/RandomIndexPackIncomplete`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:12.2/RandomIndexPackIncomplete) | error |  |
| [`ST377-1:2019:12.2/RandomIndexPackIncomplete`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:12.2/RandomIndexPackIncomplete) | error |  |
| [`ST377-1:2011:12.2/RandomIndexPackBodySid`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:12.2/RandomIndexPackBodySid) | error |  |
| [`ST377-1:2011-Am1-Am2:12.2/RandomIndexPackBodySid`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:12.2/RandomIndexPackBodySid) | error |  |
| [`ST377-1:2019:12.2/RandomIndexPackBodySid`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:12.2/RandomIndexPackBodySid) | error |  |
| [`ST377-1:2011:6.3.1/KlvLengthOverrun`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:6.3.1/KlvLengthOverrun) | error |  |
| [`ST377-1:2011-Am1-Am2:6.3.1/KlvLengthOverrun`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.3.1/KlvLengthOverrun) | error |  |
| [`ST377-1:2019:6.3.1/KlvLengthOverrun`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.3.1/KlvLengthOverrun) | error |  |
| [`ST377-1:2011:6.2.5/HeaderPartitionNotSingle`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:6.2.5/HeaderPartitionNotSingle) | error |  |
| [`ST377-1:2011-Am1-Am2:6.2.5/HeaderPartitionNotSingle`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.2.5/HeaderPartitionNotSingle) | error |  |
| [`ST377-1:2019:6.2.5/HeaderPartitionNotSingle`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.2.5/HeaderPartitionNotSingle) | error |  |
| [`ST377-1:2011:6.2.7/FooterPartitionNotLast`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:6.2.7/FooterPartitionNotLast) | error |  |
| [`ST377-1:2011-Am1-Am2:6.2.7/FooterPartitionNotLast`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.2.7/FooterPartitionNotLast) | error |  |
| [`ST377-1:2019:6.2.7/FooterPartitionNotLast`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.2.7/FooterPartitionNotLast) | error |  |
| [`ST377-1:2011:7.1/PartitionPackKeyInvalid`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/PartitionPackKeyInvalid) | error |  |
| [`ST377-1:2011-Am1-Am2:7.1/PartitionPackKeyInvalid`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/PartitionPackKeyInvalid) | error |  |
| [`ST377-1:2019:7.1/PartitionPackKeyInvalid`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/PartitionPackKeyInvalid) | error |  |
| [`ST377-1:2011:7.3.1/PartitionStatusUnknown`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.3.1/PartitionStatusUnknown) | warning |  |
| [`ST377-1:2011-Am1-Am2:7.3.1/PartitionStatusUnknown`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.3.1/PartitionStatusUnknown) | warning |  |
| [`ST377-1:2019:7.3.1/PartitionStatusUnknown`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.3.1/PartitionStatusUnknown) | warning |  |
| [`ST377-1:2011:12.2/RandomIndexPackOrder`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:12.2/RandomIndexPackOrder) | error |  |
| [`ST377-1:2011-Am1-Am2:12.2/RandomIndexPackOrder`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:12.2/RandomIndexPackOrder) | error |  |
| [`ST377-1:2019:12.2/RandomIndexPackOrder`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:12.2/RandomIndexPackOrder) | error |  |
| [`ST377-1:2011:7.1/PartitionVersionMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/PartitionVersionMismatch) | error |  |
| [`ST377-1:2011-Am1-Am2:7.1/PartitionVersionMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/PartitionVersionMismatch) | error |  |
| [`ST377-1:2019:7.1/PartitionVersionMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/PartitionVersionMismatch) | error |  |
| [`ST377-1:2011:7.1/PartitionMajorVersion`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/PartitionMajorVersion) | error |  |
| [`ST377-1:2011-Am1-Am2:7.1/PartitionMajorVersion`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/PartitionMajorVersion) | error |  |
| [`ST377-1:2019:7.1/PartitionMajorVersion`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/PartitionMajorVersion) | error |  |
| [`ST377-1:2011:7.1/PartitionMinorVersion`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/PartitionMinorVersion) | warning |  |
| [`ST377-1:2011-Am1-Am2:7.1/PartitionMinorVersion`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/PartitionMinorVersion) | warning |  |
| [`ST377-1:2019:7.1/PartitionMinorVersion`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/PartitionMinorVersion) | warning |  |
| [`ST377-1:2011:7.1/PartitionOperationalPatternMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/PartitionOperationalPatternMismatch) | error |  |
| [`ST377-1:2011-Am1-Am2:7.1/PartitionOperationalPatternMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/PartitionOperationalPatternMismatch) | error |  |
| [`ST377-1:2019:7.1/PartitionOperationalPatternMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/PartitionOperationalPatternMismatch) | error |  |
| [`ST377-1:2011:7.1/FooterPartitionOffset`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/FooterPartitionOffset) | error |  |
| [`ST377-1:2011-Am1-Am2:7.1/FooterPartitionOffset`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/FooterPartitionOffset) | error |  |
| [`ST377-1:2019:7.1/FooterPartitionOffset`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/FooterPartitionOffset) | error |  |
| [`ST377-1:2011-Am1-Am2:6.2.7/ClosedPartitionFooterPartitionZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.2.7/ClosedPartitionFooterPartitionZero) | warning |  |
| [`ST377-1:2019:6.2.7/ClosedPartitionFooterPartitionZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.2.7/ClosedPartitionFooterPartitionZero) | warning |  |
| [`ST377-1:2011:7.4.2/FooterPartitionBodyNotZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.4.2/FooterPartitionBodyNotZero) | error |  |
| [`ST377-1:2011-Am1-Am2:7.4.2/FooterPartitionBodyNotZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.4.2/FooterPartitionBodyNotZero) | error |  |
| [`ST377-1:2019:7.4.2/FooterPartitionBodyNotZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.4.2/FooterPartitionBodyNotZero) | error |  |
| [`ST377-1:2011:7.1/BodySidWithoutEssence`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/BodySidWithoutEssence) | error |  |
| [`ST377-1:2011-Am1-Am2:7.1/BodySidWithoutEssence`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/BodySidWithoutEssence) | error |  |
| [`ST377-1:2019:7.1/BodySidWithoutEssence`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/BodySidWithoutEssence) | error |  |
| [`ST377-1:2011:7.1/EssenceWithoutBodySid`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/EssenceWithoutBodySid) | error |  |
| [`ST377-1:2011-Am1-Am2:7.1/EssenceWithoutBodySid`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/EssenceWithoutBodySid) | error |  |
| [`ST377-1:2019:7.1/EssenceWithoutBodySid`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/EssenceWithoutBodySid) | error |  |
| [`ST377-1:2011:7.1/PartitionIndexSidMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/PartitionIndexSidMismatch) | error |  |
| [`ST377-1:2011-Am1-Am2:7.1/PartitionIndexSidMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/PartitionIndexSidMismatch) | error |  |
| [`ST377-1:2019:7.1/PartitionIndexSidMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/PartitionIndexSidMismatch) | error |  |
| [`ST377-1:2011:11.2.1/IndexSegmentStreamIdMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:11.2.1/IndexSegmentStreamIdMissing) | error |  |
| [`ST377-1:2011-Am1-Am2:11.2.1/IndexSegmentStreamIdMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:11.2.1/IndexSegmentStreamIdMissing) | error |  |
| [`ST377-1:2019:11.2.1/IndexSegmentStreamIdMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:11.2.1/IndexSegmentStreamIdMissing) | error |  |
| [`ST377-1:2011:9.4.3/EssenceContainerDataSidMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.4.3/EssenceContainerDataSidMismatch) | error |  |
| [`ST377-1:2011-Am1-Am2:9.4.3/EssenceContainerDataSidMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.4.3/EssenceContainerDataSidMismatch) | error |  |
| [`ST377-1:2019:9.4.3/EssenceContainerDataSidMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.4.3/EssenceContainerDataSidMismatch) | error |  |
| [`ST377-1:2011:6.2.1/EssenceContainerDataIndexSidMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:6.2.1/EssenceContainerDataIndexSidMismatch) | error |  |
| [`ST377-1:2011-Am1-Am2:6.2.1/EssenceContainerDataIndexSidMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.2.1/EssenceContainerDataIndexSidMismatch) | error |  |
| [`ST377-1:2019:6.2.1/EssenceContainerDataIndexSidMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.2.1/EssenceContainerDataIndexSidMismatch) | error |  |
| [`ST377-1:2011:7.1/BodyOffsetDiscontinuous`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/BodyOffsetDiscontinuous) | error |  |
| [`ST377-1:2011-Am1-Am2:7.1/BodyOffsetDiscontinuous`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/BodyOffsetDiscontinuous) | error |  |
| [`ST377-1:2019:7.1/BodyOffsetDiscontinuous`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/BodyOffsetDiscontinuous) | error |  |
| [`ST377-1:2011:6.2.6/BodyPartitionNotOnEditUnit`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:6.2.6/BodyPartitionNotOnEditUnit) | error |  |
| [`ST377-1:2011-Am1-Am2:6.2.6/BodyPartitionNotOnEditUnit`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.2.6/BodyPartitionNotOnEditUnit) | error |  |
| [`ST377-1:2019:6.2.6/BodyPartitionNotOnEditUnit`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.2.6/BodyPartitionNotOnEditUnit) | error |  |
| [`ST377-1:2011:9.5.5/ContainerDurationMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.5.5/ContainerDurationMismatch) | error |  |
| [`ST377-1:2011-Am1-Am2:9.5.5/ContainerDurationMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.5.5/ContainerDurationMismatch) | error |  |
| [`ST377-1:2019:9.5.5/ContainerDurationMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.5.5/ContainerDurationMismatch) | error |  |
| [`ST377-1:2011:B.7/TrackIdMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:B.7/TrackIdMissing) | error |  |
| [`ST377-1:2011-Am1-Am2:B.7/TrackIdMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:B.7/TrackIdMissing) | error |  |
| [`ST377-1:2019:B.7/TrackIdMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:B.7/TrackIdMissing) | error |  |
| [`ST377-1:2011:B.7/TrackIdZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:B.7/TrackIdZero) | error |  |
| [`ST377-1:2011-Am1-Am2:B.7/TrackIdZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:B.7/TrackIdZero) | error |  |
| [`ST377-1:2019:B.7/TrackIdZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:B.7/TrackIdZero) | error |  |
| [`ST377-1:2011:B.7/PackageTrackIdNotUnique`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:B.7/PackageTrackIdNotUnique) | error |  |
| [`ST377-1:2011-Am1-Am2:B.7/PackageTrackIdNotUnique`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:B.7/PackageTrackIdNotUnique) | error |  |
| [`ST377-1:2019:B.7/PackageTrackIdNotUnique`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:B.7/PackageTrackIdNotUnique) | error |  |
| [`ST377-1:2011:9.5.7/SourceClipTrackUnresolved`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.5.7/SourceClipTrackUnresolved) | error |  |
| [`ST377-1:2011-Am1-Am2:9.5.7/SourceClipTrackUnresolved`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.5.7/SourceClipTrackUnresolved) | error |  |
| [`ST377-1:2019:9.5.7/SourceClipTrackUnresolved`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.5.7/SourceClipTrackUnresolved) | error |  |
| [`ST377-1:2011:9.5.3/MaterialPackageClipNotEssence`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.5.3/MaterialPackageClipNotEssence) | error |  |
| [`ST377-1:2011-Am1-Am2:9.5.3/MaterialPackageClipNotEssence`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.5.3/MaterialPackageClipNotEssence) | error |  |
| [`ST377-1:2019:9.5.3/MaterialPackageClipNotEssence`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.5.3/MaterialPackageClipNotEssence) | error |  |
| [`ST377-1:2011:9.5.7/SourceClipChainEnd`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.5.7/SourceClipChainEnd) | error |  |
| [`ST377-1:2011-Am1-Am2:9.5.7/SourceClipChainEnd`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.5.7/SourceClipChainEnd) | error |  |
| [`ST377-1:2019:9.5.7/SourceClipChainEnd`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.5.7/SourceClipChainEnd) | error |  |
| [`ST377-1:2011:9.5.3/MaterialPackageOriginNotZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.5.3/MaterialPackageOriginNotZero) | error |  |
| [`ST377-1:2011-Am1-Am2:9.5.3/MaterialPackageOriginNotZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.5.3/MaterialPackageOriginNotZero) | error |  |
| [`ST377-1:2019:9.5.3/MaterialPackageOriginNotZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.5.3/MaterialPackageOriginNotZero) | error |  |
| [`ST377-1:2011:9.5.3/MaterialPackageDescriptor`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.5.3/MaterialPackageDescriptor) | error |  |
| [`ST377-1:2011-Am1-Am2:9.5.3/MaterialPackageDescriptor`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.5.3/MaterialPackageDescriptor) | error |  |
| [`ST377-1:2019:9.5.3/MaterialPackageDescriptor`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.5.3/MaterialPackageDescriptor) | error |  |
| [`ST377-1:2011:B.6/TrackNumberNotZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:B.6/TrackNumberNotZero) | warning |  |
| [`ST377-1:2011-Am1-Am2:B.6/TrackNumberNotZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:B.6/TrackNumberNotZero) | warning |  |
| [`ST377-1:2019:B.6/TrackNumberNotZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:B.6/TrackNumberNotZero) | warning |  |
| [`ST377-1:2011:E.1/MaterialPackageTrackNumberNotZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:E.1/MaterialPackageTrackNumberNotZero) | warning |  |
| [`ST377-1:2011-Am1-Am2:E.1/MaterialPackageTrackNumberNotZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:E.1/MaterialPackageTrackNumberNotZero) | warning |  |
| [`ST377-1:2019:E.1/MaterialPackageTrackNumberNotZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:E.1/MaterialPackageTrackNumberNotZero) | warning |  |
| [`ST377-1:2011:9.5.7/EssenceTrackNumberMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.5.7/EssenceTrackNumberMismatch) | error |  |
| [`ST377-1:2011-Am1-Am2:9.5.7/EssenceTrackNumberMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.5.7/EssenceTrackNumberMismatch) | error |  |
| [`ST377-1:2019:9.5.7/EssenceTrackNumberMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.5.7/EssenceTrackNumberMismatch) | error |  |
| [`ST377-1:2011:9.2.1/LocalTagNotInPrimer`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.2.1/LocalTagNotInPrimer) | error |  |
| [`ST377-1:2011-Am1-Am2:9.2.1/LocalTagNotInPrimer`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.2.1/LocalTagNotInPrimer) | error |  |
| [`ST377-1:2019:9.2.1/LocalTagNotInPrimer`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.2.1/LocalTagNotInPrimer) | error |  |
| [`ST377-1:2011:9.2/LocalTagListedTwice`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.2/LocalTagListedTwice) | error |  |
| [`ST377-1:2011-Am1-Am2:9.2/LocalTagListedTwice`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.2/LocalTagListedTwice) | error |  |
| [`ST377-1:2019:9.2/LocalTagListedTwice`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.2/LocalTagListedTwice) | error |  |
| [`ST377-1:2011:9.2/DynamicLocalTagNotSingle`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.2/DynamicLocalTagNotSingle) | error |  |
| [`ST377-1:2011-Am1-Am2:9.2/DynamicLocalTagNotSingle`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.2/DynamicLocalTagNotSingle) | error |  |
| [`ST377-1:2019:9.2/DynamicLocalTagNotSingle`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.2/DynamicLocalTagNotSingle) | error |  |
| [`ST377-1:2011:9.2.2/LocalTagZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:9.2.2/LocalTagZero) | error |  |
| [`ST377-1:2011-Am1-Am2:9.2.2/LocalTagZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:9.2.2/LocalTagZero) | error |  |
| [`ST377-1:2019:9.2.2/LocalTagZero`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:9.2.2/LocalTagZero) | error |  |
| [`ST377-1:2011:H/StaticLocalTagUnknown`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:H/StaticLocalTagUnknown) | error |  |
| [`ST377-1:2011-Am1-Am2:H/StaticLocalTagUnknown`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:H/StaticLocalTagUnknown) | error |  |
| [`ST377-1:2019:H/StaticLocalTagUnknown`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:H/StaticLocalTagUnknown) | error |  |
| [`ST377-1:2011:H/StaticLocalTagMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:H/StaticLocalTagMismatch) | error |  |
| [`ST377-1:2011-Am1-Am2:H/StaticLocalTagMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:H/StaticLocalTagMismatch) | error |  |
| [`ST377-1:2019:H/StaticLocalTagMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:H/StaticLocalTagMismatch) | error |  |
| [`ST377-1:2011:6.3.1/KlvNotContiguous`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:6.3.1/KlvNotContiguous) | error |  |
| [`ST377-1:2011-Am1-Am2:6.3.1/KlvNotContiguous`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.3.1/KlvNotContiguous) | error |  |
| [`ST377-1:2019:6.3.1/KlvNotContiguous`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.3.1/KlvNotContiguous) | error |  |
| [`ST377-1:2011:6.3.4/KlvLengthForm`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:6.3.4/KlvLengthForm) | error |  |
| [`ST377-1:2011-Am1-Am2:6.3.4/KlvLengthForm`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.3.4/KlvLengthForm) | error |  |
| [`ST377-1:2019:6.3.4/KlvLengthForm`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.3.4/KlvLengthForm) | error |  |
| [`ST377-1:2011:6.3.3/KlvFillAdjacent`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:6.3.3/KlvFillAdjacent) | warning |  |
| [`ST377-1:2011-Am1-Am2:6.3.3/KlvFillAdjacent`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.3.3/KlvFillAdjacent) | warning |  |
| [`ST377-1:2019:6.3.3/KlvFillAdjacent`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.3.3/KlvFillAdjacent) | warning |  |
| [`ST377-1:2011:6.4/PartitionItemOrder`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:6.4/PartitionItemOrder) | error |  |
| [`ST377-1:2011-Am1-Am2:6.4/PartitionItemOrder`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:6.4/PartitionItemOrder) | error |  |
| [`ST377-1:2019:6.4/PartitionItemOrder`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:6.4/PartitionItemOrder) | error |  |
| [`ST377-1:2011:7.1/HeaderByteCountMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/HeaderByteCountMismatch) | error |  |
| [`ST377-1:2011-Am1-Am2:7.1/HeaderByteCountMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/HeaderByteCountMismatch) | error |  |
| [`ST377-1:2019:7.1/HeaderByteCountMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/HeaderByteCountMismatch) | error |  |
| [`ST377-1:2011:7.1/IndexByteCountMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:7.1/IndexByteCountMismatch) | error |  |
| [`ST377-1:2011-Am1-Am2:7.1/IndexByteCountMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:7.1/IndexByteCountMismatch) | error |  |
| [`ST377-1:2019:7.1/IndexByteCountMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:7.1/IndexByteCountMismatch) | error |  |
| [`ST377-1:2011:11.2.3/IndexSegmentItemMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:11.2.3/IndexSegmentItemMissing) | error |  |
| [`ST377-1:2011-Am1-Am2:11.2.3/IndexSegmentItemMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:11.2.3/IndexSegmentItemMissing) | error |  |
| [`ST377-1:2019:11.2.3/IndexSegmentItemMissing`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:11.2.3/IndexSegmentItemMissing) | error |  |
| [`ST377-1:2011:11.2.3/IndexDurationMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:11.2.3/IndexDurationMismatch) | error |  |
| [`ST377-1:2011-Am1-Am2:11.2.3/IndexDurationMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:11.2.3/IndexDurationMismatch) | error |  |
| [`ST377-1:2019:11.2.3/IndexDurationMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:11.2.3/IndexDurationMismatch) | error |  |
| [`ST377-1:2011:11.1.9/CbrIndexDurationMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:11.1.9/CbrIndexDurationMismatch) | error |  |
| [`ST377-1:2011-Am1-Am2:11.1.9/CbrIndexDurationMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:11.1.9/CbrIndexDurationMismatch) | error |  |
| [`ST377-1:2019:11.1.9/CbrIndexDurationMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:11.1.9/CbrIndexDurationMismatch) | error |  |
| [`ST377-1:2011:11.1.9/CbrIndexSegmentCopiesDiffer`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:11.1.9/CbrIndexSegmentCopiesDiffer) | error |  |
| [`ST377-1:2011-Am1-Am2:11.1.9/CbrIndexSegmentCopiesDiffer`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:11.1.9/CbrIndexSegmentCopiesDiffer) | error |  |
| [`ST377-1:2019:11.1.9/CbrIndexSegmentCopiesDiffer`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:11.1.9/CbrIndexSegmentCopiesDiffer) | error |  |
| [`ST377-1:2011:11.2.3/IndexPredictionFlags`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:11.2.3/IndexPredictionFlags) | error |  |
| [`ST377-1:2011-Am1-Am2:11.2.3/IndexPredictionFlags`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:11.2.3/IndexPredictionFlags) | error |  |
| [`ST377-1:2019:11.2.3/IndexPredictionFlags`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:11.2.3/IndexPredictionFlags) | error |  |
| [`ST377-1:2011:11.2.1/IndexSegmentsOverlap`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:11.2.1/IndexSegmentsOverlap) | error |  |
| [`ST377-1:2011-Am1-Am2:11.2.1/IndexSegmentsOverlap`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:11.2.1/IndexSegmentsOverlap) | error |  |
| [`ST377-1:2019:11.2.1/IndexSegmentsOverlap`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:11.2.1/IndexSegmentsOverlap) | error |  |
| [`ST377-1:2011:11.2.1/IndexRepeatBeforeComplete`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:11.2.1/IndexRepeatBeforeComplete) | warning |  |
| [`ST377-1:2011-Am1-Am2:11.2.1/IndexRepeatBeforeComplete`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:11.2.1/IndexRepeatBeforeComplete) | warning |  |
| [`ST377-1:2019:11.2.1/IndexRepeatBeforeComplete`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:11.2.1/IndexRepeatBeforeComplete) | warning |  |
| [`ST377-1:2011:11.2.1/IndexRepeatOffsetMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:11.2.1/IndexRepeatOffsetMismatch) | error |  |
| [`ST377-1:2011-Am1-Am2:11.2.1/IndexRepeatOffsetMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:11.2.1/IndexRepeatOffsetMismatch) | error |  |
| [`ST377-1:2019:11.2.1/IndexRepeatOffsetMismatch`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:11.2.1/IndexRepeatOffsetMismatch) | error |  |
| [`ST377-1:2011:11.2.3/IndexEditRatesDiffer`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011:11.2.3/IndexEditRatesDiffer) | error |  |
| [`ST377-1:2011-Am1-Am2:11.2.3/IndexEditRatesDiffer`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2011-Am1-Am2:11.2.3/IndexEditRatesDiffer) | error |  |
| [`ST377-1:2019:11.2.3/IndexEditRatesDiffer`](/imferno/pr-329/reference/requirements/st377-1#ST377-1:2019:11.2.3/IndexEditRatesDiffer) | error |  |



## SMPTE ST 377-4 — MXF Multichannel Audio Labeling

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST377-4:2012:6.3/MCALinkIDMissing`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2012:6.3/MCALinkIDMissing) | error |  |
| [`ST377-4:2021:6.3/MCALinkIDMissing`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:6.3/MCALinkIDMissing) | error |  |
| [`ST377-4:2012:6.3/MCALabelDictionaryIDMissing`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2012:6.3/MCALabelDictionaryIDMissing) | error |  |
| [`ST377-4:2021:6.3/MCALabelDictionaryIDMissing`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:6.3/MCALabelDictionaryIDMissing) | error |  |
| [`ST377-4:2012:6.3/MCATagSymbolMissing`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2012:6.3/MCATagSymbolMissing) | error |  |
| [`ST377-4:2021:6.3/MCATagSymbolMissing`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:6.3/MCATagSymbolMissing) | error |  |
| [`ST377-4:2012:6.4.1/SoundfieldGroupLinkIDMismatch`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2012:6.4.1/SoundfieldGroupLinkIDMismatch) | error |  |
| [`ST377-4:2021:6.4.1/SoundfieldGroupLinkIDMismatch`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:6.4.1/SoundfieldGroupLinkIDMismatch) | error |  |
| [`ST377-4:2012:6.3.2/MCALinkIDNotUnique`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2012:6.3.2/MCALinkIDNotUnique) | error |  |
| [`ST377-4:2021:6.3.2/MCALinkIDNotUnique`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:6.3.2/MCALinkIDNotUnique) | error |  |
| [`ST377-4:2012:6.3.3/MCATagSymbolSyntax`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2012:6.3.3/MCATagSymbolSyntax) | error |  |
| [`ST377-4:2021:6.3.3/MCATagSymbolSyntax`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:6.3.3/MCATagSymbolSyntax) | error |  |
| [`ST377-4:2012:5.1.2/SoundfieldGroupUnreferenced`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2012:5.1.2/SoundfieldGroupUnreferenced) | error |  |
| [`ST377-4:2021:5.1.2.1/SoundfieldGroupUnreferenced`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:5.1.2.1/SoundfieldGroupUnreferenced) | error |  |
| [`ST377-4:2012:6.3.6/RFC5646SpokenLanguageSyntax`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2012:6.3.6/RFC5646SpokenLanguageSyntax) | error |  |
| [`ST377-4:2021:6.3.6/RFC5646SpokenLanguageSyntax`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:6.3.6/RFC5646SpokenLanguageSyntax) | warning |  |
| [`ST377-4:2021:6.3.12/MCAPartitionNumberKindUnpaired`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:6.3.12/MCAPartitionNumberKindUnpaired) | error |  |
| [`ST377-4:2021:6.3.15/MCAContentWithoutUseClass`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:6.3.15/MCAContentWithoutUseClass) | error |  |
| [`ST377-4:2021:6.3.16/MCAUseClassWithoutContent`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:6.3.16/MCAUseClassWithoutContent) | error |  |
| [`ST377-4:2021:6.3.19/SpokenLanguageAttributeWithoutLanguage`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:6.3.19/SpokenLanguageAttributeWithoutLanguage) | error |  |
| [`ST377-4:2021:6.3.20/AdditionalSpokenLanguagesWithoutLanguage`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:6.3.20/AdditionalSpokenLanguagesWithoutLanguage) | error |  |
| [`ST377-4:2021:6.3.20/AdditionalSpokenLanguagesSyntax`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:6.3.20/AdditionalSpokenLanguagesSyntax) | error |  |
| [`ST377-4:2021:6.3.21/AdditionalLanguageAttributesWithoutLanguages`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:6.3.21/AdditionalLanguageAttributesWithoutLanguages) | error |  |
| [`ST377-4:2021:6.3.21/AdditionalLanguageAttributesCount`](/imferno/pr-329/reference/requirements/st377-4#ST377-4:2021:6.3.21/AdditionalLanguageAttributesCount) | warning |  |



## SMPTE ST 382 — AES3 and Broadcast Wave Audio in MXF

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST382:2007:6/SoundTrackPerStream`](/imferno/pr-329/reference/requirements/st382#ST382:2007:6/SoundTrackPerStream) | error |  |
| [`ST382:2007-Am1-Am2:6/SoundTrackPerStream`](/imferno/pr-329/reference/requirements/st382#ST382:2007-Am1-Am2:6/SoundTrackPerStream) | error |  |
| [`ST382:2007:6.5.4/WaveElementNumber`](/imferno/pr-329/reference/requirements/st382#ST382:2007:6.5.4/WaveElementNumber) | error |  |
| [`ST382:2007-Am1-Am2:6.5.4/WaveElementNumber`](/imferno/pr-329/reference/requirements/st382#ST382:2007-Am1-Am2:6.5.4/WaveElementNumber) | error |  |
| [`ST382:2007:6.5.6/WaveClipShorterThanTrack`](/imferno/pr-329/reference/requirements/st382#ST382:2007:6.5.6/WaveClipShorterThanTrack) | warning |  |
| [`ST382:2007-Am1-Am2:6.5.6/WaveClipShorterThanTrack`](/imferno/pr-329/reference/requirements/st382#ST382:2007-Am1-Am2:6.5.6/WaveClipShorterThanTrack) | warning |  |
| [`ST382:2007:7.2/SampleRateNotAudioSamplingRate`](/imferno/pr-329/reference/requirements/st382#ST382:2007:7.2/SampleRateNotAudioSamplingRate) | warning |  |
| [`ST382:2007-Am1-Am2:7.2/SampleRateNotAudioSamplingRate`](/imferno/pr-329/reference/requirements/st382#ST382:2007-Am1-Am2:7.2/SampleRateNotAudioSamplingRate) | warning |  |



## SMPTE ST 429-5 — Timed Text Track File

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST429-5:2009:6/GenericStreamBodySidNotDistinct`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2009:6/GenericStreamBodySidNotDistinct) | error |  |
| [`ST429-5:2017:6.1/GenericStreamBodySidNotDistinct`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2017:6.1/GenericStreamBodySidNotDistinct) | error |  |
| [`ST429-5:2009:6/GenericStreamFillBeforeResource`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2009:6/GenericStreamFillBeforeResource) | error |  |
| [`ST429-5:2017:6.1/GenericStreamFillBeforeResource`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2017:6.1/GenericStreamFillBeforeResource) | error |  |
| [`ST429-5:2009:6/GenericStreamMoreThanOneItem`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2009:6/GenericStreamMoreThanOneItem) | error |  |
| [`ST429-5:2017:6.1/GenericStreamMoreThanOneItem`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2017:6.1/GenericStreamMoreThanOneItem) | error |  |
| [`ST429-5:2009:6/AncillaryResourceKey`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2009:6/AncillaryResourceKey) | warning |  |
| [`ST429-5:2017:6.1/AncillaryResourceKey`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2017:6.1/AncillaryResourceKey) | error |  |
| [`ST429-5:2009:6.2/GenericStreamIndexed`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2009:6.2/GenericStreamIndexed) | error |  |
| [`ST429-5:2017:6.3/GenericStreamIndexed`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2017:6.3/GenericStreamIndexed) | error |  |
| [`ST429-5:2009:7.5/AncillaryResourceStreamMismatch`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2009:7.5/AncillaryResourceStreamMismatch) | error |  |
| [`ST429-5:2017:7.5/AncillaryResourceStreamMismatch`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2017:7.5/AncillaryResourceStreamMismatch) | error |  |
| [`ST429-5:2009:8/AncillaryResourceEncryptedAlone`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2009:8/AncillaryResourceEncryptedAlone) | error |  |
| [`ST429-5:2017:8/AncillaryResourceEncryptedAlone`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2017:8/AncillaryResourceEncryptedAlone) | error |  |
| [`ST429-5:2009:8/AncillaryResourceContextDiffers`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2009:8/AncillaryResourceContextDiffers) | error |  |
| [`ST429-5:2017:8/AncillaryResourceContextDiffers`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2017:8/AncillaryResourceContextDiffers) | error |  |
| [`ST429-5:2009:8/AncillaryResourceSequenceNumber`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2009:8/AncillaryResourceSequenceNumber) | error |  |
| [`ST429-5:2017:8/AncillaryResourceSequenceNumber`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2017:8/AncillaryResourceSequenceNumber) | error |  |
| [`ST429-5:2009:7/PartitionsTooFew`](/imferno/pr-329/reference/requirements/st429-5#ST429-5:2009:7/PartitionsTooFew) | error |  |



## SMPTE ST 429-6 — MXF Track File Essence Encryption

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST429-6:2006:4/EncryptedContainerLabelMissing`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:4/EncryptedContainerLabelMissing) | error |  |
| [`ST429-6:2006:4/FileDescriptorContainerEncrypted`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:4/FileDescriptorContainerEncrypted) | error |  |
| [`ST429-6:2006:4/PlaintextContainerLabelListed`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:4/PlaintextContainerLabelListed) | error |  |
| [`ST429-6:2006:4/FileDescriptorContainerNotSource`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:4/FileDescriptorContainerNotSource) | error |  |
| [`ST429-6:2006:6.7/CryptographicKeyIdNotUuid`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:6.7/CryptographicKeyIdNotUuid) | error |  |
| [`ST429-6:2006:5/CryptographicFrameworkLabelMissing`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:5/CryptographicFrameworkLabelMissing) | error |  |
| [`ST429-6:2006:5/CryptographicContextMissing`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:5/CryptographicContextMissing) | error |  |
| [`ST429-6:2006:6.5/CipherAlgorithmNotListed`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:6.5/CipherAlgorithmNotListed) | error |  |
| [`ST429-6:2006:6.6/MicAlgorithmNotListed`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:6.6/MicAlgorithmNotListed) | error |  |
| [`ST429-6:2006:7.3/ContextLinkUnknown`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:7.3/ContextLinkUnknown) | warning |  |
| [`ST429-6:2006:8.1/TripletContextsDiffer`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:8.1/TripletContextsDiffer) | error |  |
| [`ST429-6:2006:7.4/PlaintextOffsetBeyondSourceLength`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:7.4/PlaintextOffsetBeyondSourceLength) | error |  |
| [`ST429-6:2006:7.7/EncryptedSourceValueLength`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:7.7/EncryptedSourceValueLength) | error |  |
| [`ST429-6:2006:7.5/SourceKeyNotEssenceElement`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:7.5/SourceKeyNotEssenceElement) | warning |  |
| [`ST429-6:2006:7.8/TripletOptionalItems`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:7.8/TripletOptionalItems) | error |  |
| [`ST429-6:2006:7.8/TrackFileIdNotConstant`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:7.8/TrackFileIdNotConstant) | error |  |
| [`ST429-6:2006:7.9/SequenceNumberNotIncrementing`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:7.9/SequenceNumberNotIncrementing) | error |  |
| [`ST429-6:2006:7.9/SequenceNumberFirstNotOne`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:7.9/SequenceNumberFirstNotOne) | warning |  |
| [`ST429-6:2006:7.10/MicKeyDerivation`](/imferno/pr-329/reference/requirements/st429-6#ST429-6:2006:7.10/MicKeyDerivation) | warning |  |



## SMPTE ST 429-8 — Packing List

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST429-8:2007:6.1/AssetIdNotFromAsset`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:6.1/AssetIdNotFromAsset) | error |  |
| [`ST429-8:2007:5.10/SignatureDigestMismatch`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5.10/SignatureDigestMismatch) | error |  |
| [`ST429-8:2007:5.10/SignatureValueInvalid`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5.10/SignatureValueInvalid) | error |  |
| [`ST429-8:2007:5.10/SignatureChainIncomplete`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5.10/SignatureChainIncomplete) | error |  |
| [`ST429-8:2007:5.10/SignatureIssuerSerialMismatch`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5.10/SignatureIssuerSerialMismatch) | error |  |
| [`ST429-8:2007:5.9/SignerNotSigningCertificate`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5.9/SignerNotSigningCertificate) | error |  |
| [`ST429-8:2007:6.4/SizeMismatch`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:6.4/SizeMismatch) | error |  |
| [`ST429-8:2007:6.3/ChecksumMismatch`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:6.3/ChecksumMismatch) | error |  |
| [`ST429-8:2007:5/MalformedXml`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5/MalformedXml) | error |  |
| [`ST429-8:2007:5.9/SignerWithoutSignature`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5.9/SignerWithoutSignature) | error |  |
| [`ST429-8:2007:5.10/SignatureWithoutSigner`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5.10/SignatureWithoutSigner) | error |  |
| [`ST429-8:2007:5.9/SignerX509Data`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5.9/SignerX509Data) | error |  |
| [`ST429-8:2007:5.10/SignatureKeyInfoMissing`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5.10/SignatureKeyInfoMissing) | error |  |
| [`ST429-8:2007:5.10/SignatureNotEnveloped`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5.10/SignatureNotEnveloped) | error |  |
| [`ST429-8:2007:5.10/SignatureDigestMethod`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5.10/SignatureDigestMethod) | error |  |
| [`ST429-8:2007:5.10/SignatureTransform`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5.10/SignatureTransform) | error |  |
| [`ST429-8:2007:5.10/SignatureCanonicalizationMethod`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5.10/SignatureCanonicalizationMethod) | error |  |
| [`ST429-8:2007:5.10/SignatureMethod`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5.10/SignatureMethod) | error |  |
| [`ST429-8:2007:5.10/SignatureX509Data`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:5.10/SignatureX509Data) | error |  |
| [`ST429-8:2007:6.5/TypeNotMime`](/imferno/pr-329/reference/requirements/st429-8#ST429-8:2007:6.5/TypeNotMime) | error |  |



## SMPTE ST 429-9 — Asset Mapping and File Segmentation

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST429-9:2014:A.4/AssetMapFolderNameTooLong`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:A.4/AssetMapFolderNameTooLong) | error |  |
| [`ST429-9:2014:11/AssetListEmpty`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:11/AssetListEmpty) | critical |  |
| [`ST429-9:2014:8/VolindexMissing`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:8/VolindexMissing) | info |  |
| [`ST429-9:2014:8/MalformedXml`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:8/MalformedXml) | info |  |
| [`ST429-9:2014:A.2/PathNotRelative`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:A.2/PathNotRelative) | error |  |
| [`ST429-9:2014:A.2/PathCharacters`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:A.2/PathCharacters) | error |  |
| [`ST429-9:2014:A.2/PathTooLong`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:A.2/PathTooLong) | error |  |
| [`ST429-9:2014:A.2/PathTooManySegments`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:A.2/PathTooManySegments) | error |  |
| [`ST429-9:2014:A.2/PathDuplicate`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:A.2/PathDuplicate) | error |  |
| [`ST429-9:2014:A.4/AssetMapFileName`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:A.4/AssetMapFileName) | error |  |
| [`ST429-9:2014:6.3/AssetMapHasNoPackingList`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:6.3/AssetMapHasNoPackingList) | critical |  |
| [`ST429-9:2014:6.3/PklIdNotInAssetMap`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:6.3/PklIdNotInAssetMap) | error |  |
| [`ST429-9:2014:11/AssetMapMalformedXml`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:11/AssetMapMalformedXml) | error |  |
| [`ST429-9:2014:6.3/PackingListFlagNotPkl`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:6.3/PackingListFlagNotPkl) | error |  |
| [`ST429-9:2014:5.4/VolumeCountNotOne`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:5.4/VolumeCountNotOne) | error |  |
| [`ST429-9:2014:6.4/ChunkCountNotOne`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:6.4/ChunkCountNotOne) | error |  |
| [`ST429-9:2014:7.2/ChunkVolumeIndexNotOne`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:7.2/ChunkVolumeIndexNotOne) | error |  |
| [`ST429-9:2014:7.3/ChunkOffsetNotZero`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:7.3/ChunkOffsetNotZero) | error |  |
| [`ST429-9:2014:7.4/ChunkLengthMismatch`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:7.4/ChunkLengthMismatch) | error |  |
| [`ST429-9:2014:A.2/SymbolicLink`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:A.2/SymbolicLink) | warning |  |
| [`ST429-9:2014:4.2/AssetMapNamespace`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:4.2/AssetMapNamespace) | error |  |
| [`ST429-9:2014:5/MultipleAssetMaps`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:5/MultipleAssetMaps) | error |  |
| [`ST429-9:2014:A.2/PathCase`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:A.2/PathCase) | error |  |
| [`ST429-9:2014:A.3/AssetMapNotUtf8`](/imferno/pr-329/reference/requirements/st429-9#ST429-9:2014:A.3/AssetMapNotUtf8) | error |  |



## SMPTE ST 430-2 — Digital Certificate

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST430-2:2006:5.2/CertificateNotVersion3`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:5.2/CertificateNotVersion3) | error |  |
| [`ST430-2:2017:5.2/CertificateNotVersion3`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:5.2/CertificateNotVersion3) | error |  |
| [`ST430-2:2006:5.2/CertificateSignatureAlgorithm`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:5.2/CertificateSignatureAlgorithm) | error |  |
| [`ST430-2:2017:5.2/CertificateSignatureAlgorithm`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:5.2/CertificateSignatureAlgorithm) | error |  |
| [`ST430-2:2006:5.2/CertificatePublicKey`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:5.2/CertificatePublicKey) | error |  |
| [`ST430-2:2017:5.2/CertificatePublicKey`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:5.2/CertificatePublicKey) | error |  |
| [`ST430-2:2006:5.2/CertificateSerialNumber`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:5.2/CertificateSerialNumber) | error |  |
| [`ST430-2:2017:5.2/CertificateSerialNumber`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:5.2/CertificateSerialNumber) | error |  |
| [`ST430-2:2006:5.2/CertificateValidityEncoding`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:5.2/CertificateValidityEncoding) | error |  |
| [`ST430-2:2017:5.2/CertificateValidityEncoding`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:5.2/CertificateValidityEncoding) | error |  |
| [`ST430-2:2006:5.2/CertificateRequiredExtensionMissing`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:5.2/CertificateRequiredExtensionMissing) | error |  |
| [`ST430-2:2017:5.2/CertificateRequiredExtensionMissing`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:5.2/CertificateRequiredExtensionMissing) | error |  |
| [`ST430-2:2006:6.2/CertificateUnknownCriticalExtension`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:6.2/CertificateUnknownCriticalExtension) | warning |  |
| [`ST430-2:2017:6.2/CertificateUnknownCriticalExtension`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:6.2/CertificateUnknownCriticalExtension) | warning |  |
| [`ST430-2:2006:5.2/CertificateBasicConstraints`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:5.2/CertificateBasicConstraints) | error |  |
| [`ST430-2:2017:5.2/CertificateBasicConstraints`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:5.2/CertificateBasicConstraints) | error |  |
| [`ST430-2:2006:6.2/CertificateKeyUsage`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:6.2/CertificateKeyUsage) | error |  |
| [`ST430-2:2017:6.2/CertificateKeyUsage`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:6.2/CertificateKeyUsage) | error |  |
| [`ST430-2:2006:5.2/CertificateCaCrlSign`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:5.2/CertificateCaCrlSign) | warning |  |
| [`ST430-2:2017:5.2/CertificateCaCrlSign`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:5.2/CertificateCaCrlSign) | warning |  |
| [`ST430-2:2006:B/CertificateSigningCertificateIsCa`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:B/CertificateSigningCertificateIsCa) | info |  |
| [`ST430-2:2017:B/CertificateSigningCertificateIsCa`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:B/CertificateSigningCertificateIsCa) | info |  |
| [`ST430-2:2006:5.3/CertificateNameAttributes`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:5.3/CertificateNameAttributes) | error |  |
| [`ST430-2:2017:5.3/CertificateNameAttributes`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:5.3/CertificateNameAttributes) | error |  |
| [`ST430-2:2006:5.3.2/CertificateOrganizationNameMismatch`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:5.3.2/CertificateOrganizationNameMismatch) | error |  |
| [`ST430-2:2017:5.3.2/CertificateOrganizationNameMismatch`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:5.3.2/CertificateOrganizationNameMismatch) | error |  |
| [`ST430-2:2006:5.3.4/CertificateCommonNameRoles`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:5.3.4/CertificateCommonNameRoles) | error |  |
| [`ST430-2:2017:5.3.4/CertificateCommonNameRoles`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:5.3.4/CertificateCommonNameRoles) | error |  |
| [`ST430-2:2006:5.3.1/CertificateDnQualifier`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:5.3.1/CertificateDnQualifier) | error |  |
| [`ST430-2:2017:5.3.1/CertificateDnQualifier`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:5.3.1/CertificateDnQualifier) | error |  |
| [`ST430-2:2006:6.2/CertificateAuthorityKeyIdentifier`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:6.2/CertificateAuthorityKeyIdentifier) | error |  |
| [`ST430-2:2017:6.2/CertificateAuthorityKeyIdentifier`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:6.2/CertificateAuthorityKeyIdentifier) | error |  |
| [`ST430-2:2006:6.2/CertificateValidityNotNested`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:6.2/CertificateValidityNotNested) | error |  |
| [`ST430-2:2017:6.2/CertificateValidityNotNested`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:6.2/CertificateValidityNotNested) | error |  |
| [`ST430-2:2006:5.2/CertificateNotUnique`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2006:5.2/CertificateNotUnique) | warning |  |
| [`ST430-2:2017:5.2/CertificateNotUnique`](/imferno/pr-329/reference/requirements/st430-2#ST430-2:2017:5.2/CertificateNotUnique) | warning |  |



## SMPTE ST 436-1 — VI Lines and Ancillary Data in MXF

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST436-1:2013:7.1/AncElementKeyNotConstant`](/imferno/pr-329/reference/requirements/st436-1#ST436-1:2013:7.1/AncElementKeyNotConstant) | error |  |
| [`ST436-1:2013:5.1/StructuresNotInLineOrder`](/imferno/pr-329/reference/requirements/st436-1#ST436-1:2013:5.1/StructuresNotInLineOrder) | error |  |
| [`ST436-1:2013:7.2/AncPacketSampleCount`](/imferno/pr-329/reference/requirements/st436-1#ST436-1:2013:7.2/AncPacketSampleCount) | error |  |



## SMPTE ST 2052-1 — Timed Text Format (SMPTE-TT)

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2052-1:2010:5.8/TtmlNamespaceError`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.8/TtmlNamespaceError) | error |  |
| [`ST2052-1:2010:5.8/TtmlAttributeNotAllowed`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.8/TtmlAttributeNotAllowed) | warning |  |
| [`ST2052-1:2010:5.8/TtmlContentModelViolation`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.8/TtmlContentModelViolation) | error |  |
| [`ST2052-1:2010:5.8/TtmlAttributeMissing`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.8/TtmlAttributeMissing) | error |  |
| [`ST2052-1:2010:5.8/TtmlAttributeValueInvalid`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.8/TtmlAttributeValueInvalid) | error |  |
| [`ST2052-1:2010:5.8/TtmlIdInvalid`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.8/TtmlIdInvalid) | error |  |
| [`ST2052-1:2010:5.8/TtmlReferenceInvalid`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.8/TtmlReferenceInvalid) | error |  |
| [`ST2052-1:2010:5.7.2.1/DataPlacement`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.7.2.1/DataPlacement) | error |  |
| [`ST2052-1:2010:5.7.3.1/ImagePlacement`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.7.3.1/ImagePlacement) | error |  |
| [`ST2052-1:2010:5.7.4.1/InformationPlacement`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.7.4.1/InformationPlacement) | error |  |
| [`ST2052-1:2010:5.7.2/EncodedContentInvalid`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.7.2/EncodedContentInvalid) | error |  |
| [`ST2052-1:2010:5.7.4.1/InformationValueInvalid`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.7.4.1/InformationValueInvalid) | error |  |
| [`ST2052-1:2010:5.5.2/BackgroundImageValueInvalid`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.5.2/BackgroundImageValueInvalid) | error |  |
| [`ST2052-1:2010:5.5.5/BackgroundImageReference`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.5.5/BackgroundImageReference) | error |  |
| [`ST2052-1:2010:5.5.5/BackgroundImageExtension`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.5.5/BackgroundImageExtension) | error |  |
| [`ST2052-1:2010:5.8/ProfileDesignator`](/imferno/pr-329/reference/requirements/st2052-1#ST2052-1:2010:5.8/ProfileDesignator) | warning |  |



## SMPTE ST 2065-5 — ACES in the MXF Generic Container

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2065-5:2016:7.1/PictureElementKey`](/imferno/pr-329/reference/requirements/st2065-5#ST2065-5:2016:7.1/PictureElementKey) | error |  |
| [`ST2065-5:2016:6/ImageSizeNotConstant`](/imferno/pr-329/reference/requirements/st2065-5#ST2065-5:2016:6/ImageSizeNotConstant) | error |  |



## SMPTE ST 2067-2 — Core Constraints

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2067-2:2013:6.9/SignatureKeyInfoMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.9/SignatureKeyInfoMissing) | error |  |
| [`ST2067-2:2016:6.9/SignatureKeyInfoMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.9/SignatureKeyInfoMissing) | error |  |
| [`ST2067-2:2020:6.9/SignatureKeyInfoMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.9/SignatureKeyInfoMissing) | error |  |
| [`ST2067-2:2013:6.9/SignatureNotEnveloped`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.9/SignatureNotEnveloped) | error |  |
| [`ST2067-2:2016:6.9/SignatureNotEnveloped`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.9/SignatureNotEnveloped) | error |  |
| [`ST2067-2:2020:6.9/SignatureNotEnveloped`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.9/SignatureNotEnveloped) | error |  |
| [`ST2067-2:2013:6.9/SignatureDigestMethod`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.9/SignatureDigestMethod) | error |  |
| [`ST2067-2:2016:6.9/SignatureDigestMethod`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.9/SignatureDigestMethod) | error |  |
| [`ST2067-2:2020:6.9/SignatureDigestMethod`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.9/SignatureDigestMethod) | error |  |
| [`ST2067-2:2013:6.9/SignatureTransform`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.9/SignatureTransform) | error |  |
| [`ST2067-2:2016:6.9/SignatureTransform`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.9/SignatureTransform) | error |  |
| [`ST2067-2:2020:6.9/SignatureTransform`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.9/SignatureTransform) | error |  |
| [`ST2067-2:2013:6.9/SignatureCanonicalizationMethod`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.9/SignatureCanonicalizationMethod) | error |  |
| [`ST2067-2:2016:6.9/SignatureCanonicalizationMethod`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.9/SignatureCanonicalizationMethod) | error |  |
| [`ST2067-2:2020:6.9/SignatureCanonicalizationMethod`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.9/SignatureCanonicalizationMethod) | error |  |
| [`ST2067-2:2013:6.9/SignatureMethod`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.9/SignatureMethod) | error |  |
| [`ST2067-2:2016:6.9/SignatureMethod`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.9/SignatureMethod) | error |  |
| [`ST2067-2:2020:6.9/SignatureMethod`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.9/SignatureMethod) | error |  |
| [`ST2067-2:2013:6.9/SignatureX509Data`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.9/SignatureX509Data) | error |  |
| [`ST2067-2:2016:6.9/SignatureX509Data`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.9/SignatureX509Data) | error |  |
| [`ST2067-2:2020:6.9/SignatureX509Data`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.9/SignatureX509Data) | error |  |
| [`ST2067-2:2013:6.9/SignatureChainIncomplete`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.9/SignatureChainIncomplete) | error |  |
| [`ST2067-2:2016:6.9/SignatureChainIncomplete`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.9/SignatureChainIncomplete) | error |  |
| [`ST2067-2:2020:6.9/SignatureChainIncomplete`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.9/SignatureChainIncomplete) | error |  |
| [`ST2067-2:2013:6.9/SignatureIssuerSerialMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.9/SignatureIssuerSerialMismatch) | error |  |
| [`ST2067-2:2016:6.9/SignatureIssuerSerialMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.9/SignatureIssuerSerialMismatch) | error |  |
| [`ST2067-2:2020:6.9/SignatureIssuerSerialMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.9/SignatureIssuerSerialMismatch) | error |  |
| [`ST2067-2:2013:6.9/SignatureIssuerName`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.9/SignatureIssuerName) | error |  |
| [`ST2067-2:2016:6.9/SignatureIssuerName`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.9/SignatureIssuerName) | error |  |
| [`ST2067-2:2020:6.9/SignatureIssuerName`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.9/SignatureIssuerName) | error |  |
| [`ST2067-2:2013:6.9/SignatureIssuerNameNotStrict`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.9/SignatureIssuerNameNotStrict) | warning |  |
| [`ST2067-2:2016:6.9/SignatureIssuerNameNotStrict`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.9/SignatureIssuerNameNotStrict) | warning |  |
| [`ST2067-2:2020:6.9/SignatureIssuerNameNotStrict`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.9/SignatureIssuerNameNotStrict) | warning |  |
| [`ST2067-2:2013:6.1/NotImfCompositionPlaylist`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.1/NotImfCompositionPlaylist) | error |  |
| [`ST2067-2:2016:6.1/NotImfCompositionPlaylist`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.1/NotImfCompositionPlaylist) | error |  |
| [`ST2067-2:2020:6.1/NotImfCompositionPlaylist`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.1/NotImfCompositionPlaylist) | error |  |
| [`ST2067-2:2013:6.1/ApplicationCplMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.1/ApplicationCplMismatch) | warning |  |
| [`ST2067-2:2016:6.1/ApplicationCplMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.1/ApplicationCplMismatch) | warning |  |
| [`ST2067-2:2020:6.1/ApplicationCplMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.1/ApplicationCplMismatch) | warning |  |
| [`ST2067-2:2013:6.1/ApplicationIdentificationMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.1/ApplicationIdentificationMissing) | error |  |
| [`ST2067-2:2016:6.1/ApplicationIdentificationMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.1/ApplicationIdentificationMissing) | error |  |
| [`ST2067-2:2020:6.1/ApplicationIdentificationMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.1/ApplicationIdentificationMissing) | error |  |
| [`ST2067-2:2013:6.1/ApplicationIdentificationDuplicate`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.1/ApplicationIdentificationDuplicate) | error |  |
| [`ST2067-2:2016:6.1/ApplicationIdentificationDuplicate`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.1/ApplicationIdentificationDuplicate) | error |  |
| [`ST2067-2:2020:6.1/ApplicationIdentificationDuplicate`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.1/ApplicationIdentificationDuplicate) | error |  |
| [`ST2067-2:2013:7.1/NoPackingList`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:7.1/NoPackingList) | critical |  |
| [`ST2067-2:2016:7.2.1/NoCpls`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:7.2.1/NoCpls) | info |  |
| [`ST2067-2:2020:7.2/NoCpls`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:7.2/NoCpls) | info |  |
| [`ST2067-2:2016:K/SizeMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:K/SizeMismatch) | error |  |
| [`ST2067-2:2020:J/SizeMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:J/SizeMismatch) | error |  |
| [`ST2067-2:2013:7.1/FileNotFound`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:7.1/FileNotFound) | error |  |
| [`ST2067-2:2016:7.2.1/FileNotFound`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:7.2.1/FileNotFound) | error |  |
| [`ST2067-2:2020:7.2/FileNotFound`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:7.2/FileNotFound) | error |  |
| [`ST2067-2:2016:K/ChecksumMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:K/ChecksumMismatch) | error |  |
| [`ST2067-2:2020:J/ChecksumMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:J/ChecksumMismatch) | error |  |
| [`ST2067-2:2013:7.2/PackingListsDisagreeOnAsset`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:7.2/PackingListsDisagreeOnAsset) | error |  |
| [`ST2067-2:2016:7.3.1/PackingListsDisagreeOnAsset`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:7.3.1/PackingListsDisagreeOnAsset) | warning |  |
| [`ST2067-2:2020:7.3.1/PackingListsDisagreeOnAsset`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:7.3.1/PackingListsDisagreeOnAsset) | warning |  |
| [`ST2067-2:2016:8.3/UnresolvedUuid`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:8.3/UnresolvedUuid) | warning |  |
| [`ST2067-2:2020:8.3/UnresolvedUuid`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:8.3/UnresolvedUuid) | warning |  |
| [`ST2067-2:2013:7.6/TrackFileNotInPackage`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:7.6/TrackFileNotInPackage) | info |  |
| [`ST2067-2:2016:7.2.3/TrackFileNotInPackage`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:7.2.3/TrackFileNotInPackage) | info |  |
| [`ST2067-2:2020:7.2/TrackFileNotInPackage`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:7.2/TrackFileNotInPackage) | info |  |
| [`ST2067-2:2013:7.2/DuplicateUuid`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:7.2/DuplicateUuid) | error |  |
| [`ST2067-2:2016:7.3.1/DuplicateUuid`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:7.3.1/DuplicateUuid) | error |  |
| [`ST2067-2:2020:7.3.1/DuplicateUuid`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:7.3.1/DuplicateUuid) | error |  |
| [`ST2067-2:2013:7.1/PklUnknownNamespace`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:7.1/PklUnknownNamespace) | error |  |
| [`ST2067-2:2016:K/PklUnknownNamespace`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:K/PklUnknownNamespace) | error |  |
| [`ST2067-2:2020:J/PklUnknownNamespace`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:J/PklUnknownNamespace) | error |  |
| [`ST2067-2:2013:6.3/VirtualTrackEditRate`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3/VirtualTrackEditRate) | error |  |
| [`ST2067-2:2016:6.3/VirtualTrackEditRate`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3/VirtualTrackEditRate) | error |  |
| [`ST2067-2:2020:6.3/VirtualTrackEditRate`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3/VirtualTrackEditRate) | error |  |
| [`ST2067-2:2013:5.4.2/TimedTextSampleRate`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.2/TimedTextSampleRate) | error |  |
| [`ST2067-2:2016:5.4.2/TimedTextSampleRate`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.2/TimedTextSampleRate) | error |  |
| [`ST2067-2:2020:5.4.2/TimedTextSampleRate`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.2/TimedTextSampleRate) | error |  |
| [`ST2067-2:2013:I/TimedTextEmptyLanguageTag`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:I/TimedTextEmptyLanguageTag) | error |  |
| [`ST2067-2:2016:I/TimedTextEmptyLanguageTag`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:I/TimedTextEmptyLanguageTag) | error |  |
| [`ST2067-2:2020:H/TimedTextEmptyLanguageTag`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:H/TimedTextEmptyLanguageTag) | error |  |
| [`ST2067-2:2013:I/TimedTextMalformedLanguageTag`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:I/TimedTextMalformedLanguageTag) | error |  |
| [`ST2067-2:2016:I/TimedTextMalformedLanguageTag`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:I/TimedTextMalformedLanguageTag) | error |  |
| [`ST2067-2:2020:H/TimedTextMalformedLanguageTag`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:H/TimedTextMalformedLanguageTag) | error |  |
| [`ST2067-2:2013:5.3.4.1/AudioSampleRate`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.4.1/AudioSampleRate) | error |  |
| [`ST2067-2:2016:5.3.4.1/AudioSampleRate`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.4.1/AudioSampleRate) | error |  |
| [`ST2067-2:2020:5.3.4.1/AudioSampleRate`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.4.1/AudioSampleRate) | error |  |
| [`ST2067-2:2013:5.3.4.1/ChannelCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.4.1/ChannelCount) | error |  |
| [`ST2067-2:2016:5.3.4.1/ChannelCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.4.1/ChannelCount) | error |  |
| [`ST2067-2:2020:5.3.4.1/ChannelCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.4.1/ChannelCount) | error |  |
| [`ST2067-2:2013:5.3.2.1/ChannelCountZero`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.2.1/ChannelCountZero) | error |  |
| [`ST2067-2:2016:5.3.2.1/ChannelCountZero`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.2.1/ChannelCountZero) | error |  |
| [`ST2067-2:2020:5.3.2.1/ChannelCountZero`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.2.1/ChannelCountZero) | error |  |
| [`ST2067-2:2013:5.3.6.2/MCASubDescriptors`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.2/MCASubDescriptors) | error |  |
| [`ST2067-2:2016:5.3.6.2/MCASubDescriptors`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.2/MCASubDescriptors) | error |  |
| [`ST2067-2:2020:5.3.6.2/MCASubDescriptors`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.2/MCASubDescriptors) | error |  |
| [`ST2067-2:2013:5.3.6.3/SoundfieldGroup`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.3/SoundfieldGroup) | error |  |
| [`ST2067-2:2016:5.3.6.3/SoundfieldGroup`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.3/SoundfieldGroup) | error |  |
| [`ST2067-2:2020:5.3.6.3/SoundfieldGroup`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.3/SoundfieldGroup) | error |  |
| [`ST2067-2:2013:5.3.6.1/MCATagSymbol`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.1/MCATagSymbol) | error |  |
| [`ST2067-2:2016:5.3.6.1/MCATagSymbol`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.1/MCATagSymbol) | error |  |
| [`ST2067-2:2020:5.3.6.1/MCATagSymbol`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.1/MCATagSymbol) | error |  |
| [`ST2067-2:2013:5.3.6.6/SoundfieldChannelCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.6/SoundfieldChannelCount) | error |  |
| [`ST2067-2:2016:5.3.6.6/SoundfieldChannelCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.6/SoundfieldChannelCount) | error |  |
| [`ST2067-2:2020:5.3.6.6/SoundfieldChannelCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.6/SoundfieldChannelCount) | error |  |
| [`ST2067-2:2013:6.8/EssenceDescriptorList`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.8/EssenceDescriptorList) | error |  |
| [`ST2067-2:2016:6.8/EssenceDescriptorList`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.8/EssenceDescriptorList) | error |  |
| [`ST2067-2:2020:6.8/EssenceDescriptorList`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.8/EssenceDescriptorList) | error |  |
| [`ST2067-2:2013:6.8/EssenceDescriptorContainerFormatMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.8/EssenceDescriptorContainerFormatMissing) | error |  |
| [`ST2067-2:2016:6.8/EssenceDescriptorContainerFormatMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.8/EssenceDescriptorContainerFormatMissing) | error |  |
| [`ST2067-2:2020:6.8/EssenceDescriptorContainerFormatMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.8/EssenceDescriptorContainerFormatMissing) | error |  |
| [`ST2067-2:2013:6.8/EssenceDescriptorDiffersFromTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.8/EssenceDescriptorDiffersFromTrackFile) | error |  |
| [`ST2067-2:2016:6.8/EssenceDescriptorDiffersFromTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.8/EssenceDescriptorDiffersFromTrackFile) | error |  |
| [`ST2067-2:2020:6.8/EssenceDescriptorDiffersFromTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.8/EssenceDescriptorDiffersFromTrackFile) | error |  |
| [`ST2067-2:2013:7.2/CplIdAssetMapMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:7.2/CplIdAssetMapMismatch) | error |  |
| [`ST2067-2:2016:7.3.1/CplIdAssetMapMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:7.3.1/CplIdAssetMapMismatch) | error |  |
| [`ST2067-2:2020:7.3.1/CplIdAssetMapMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:7.3.1/CplIdAssetMapMismatch) | error |  |
| [`ST2067-2:2013:5.1.1/OperationalPatternNotOP1A`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.1.1/OperationalPatternNotOP1A) | error |  |
| [`ST2067-2:2016:5.1.1/OperationalPatternNotOP1A`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.1.1/OperationalPatternNotOP1A) | error |  |
| [`ST2067-2:2020:5.1.1/OperationalPatternNotOP1A`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.1.1/OperationalPatternNotOP1A) | error |  |
| [`ST2067-2:2013:5.3.4.1/SoundDescriptorNotWAVEPCM`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.4.1/SoundDescriptorNotWAVEPCM) | error |  |
| [`ST2067-2:2016:5.3.4.1/SoundDescriptorNotWAVEPCM`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.4.1/SoundDescriptorNotWAVEPCM) | error |  |
| [`ST2067-2:2020:5.3.4.1/SoundDescriptorNotWAVEPCM`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.4.1/SoundDescriptorNotWAVEPCM) | error |  |
| [`ST2067-2:2013:5.3.2.2/AudioSampleRateUnsupported`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.2.2/AudioSampleRateUnsupported) | error |  |
| [`ST2067-2:2016:5.3.2.2/AudioSampleRateUnsupported`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.2.2/AudioSampleRateUnsupported) | error |  |
| [`ST2067-2:2020:5.3.2.2/AudioSampleRateUnsupported`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.2.2/AudioSampleRateUnsupported) | error |  |
| [`ST2067-2:2013:5.3.2.3/QuantizationBitsNot24`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.2.3/QuantizationBitsNot24) | error |  |
| [`ST2067-2:2016:5.3.2.3/QuantizationBitsNot24`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.2.3/QuantizationBitsNot24) | error |  |
| [`ST2067-2:2020:5.3.2.3/QuantizationBitsNot24`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.2.3/QuantizationBitsNot24) | error |  |
| [`ST2067-2:2013:5.3.6.2/ChannelLabelCountMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.2/ChannelLabelCountMismatch) | error |  |
| [`ST2067-2:2016:5.3.6.2/ChannelLabelCountMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.2/ChannelLabelCountMismatch) | error |  |
| [`ST2067-2:2020:5.3.6.2/ChannelLabelCountMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.2/ChannelLabelCountMismatch) | error |  |
| [`ST2067-2:2016:5.3.6.5/MCAChannelIDMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.5/MCAChannelIDMissing) | error |  |
| [`ST2067-2:2020:5.3.6.5/MCAChannelIDMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.5/MCAChannelIDMissing) | error |  |
| [`ST2067-2:2013:5.3.6.3/SoundFieldGroupLabelCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.3/SoundFieldGroupLabelCount) | error |  |
| [`ST2067-2:2016:5.3.6.3/SoundFieldGroupLabelCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.3/SoundFieldGroupLabelCount) | error |  |
| [`ST2067-2:2020:5.3.6.3/SoundFieldGroupLabelCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.3/SoundFieldGroupLabelCount) | error |  |
| [`ST2067-2:2013:5.3.6.5/SoundfieldGroupLinkIDMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.5/SoundfieldGroupLinkIDMissing) | error |  |
| [`ST2067-2:2016:5.3.6.5/SoundfieldGroupLinkIDMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.5/SoundfieldGroupLinkIDMissing) | error |  |
| [`ST2067-2:2020:5.3.6.5/SoundfieldGroupLinkIDMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.5/SoundfieldGroupLinkIDMissing) | error |  |
| [`ST2067-2:2013:5.3.3/AudioNotClipWrapped`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.3/AudioNotClipWrapped) | error |  |
| [`ST2067-2:2016:5.3.3/AudioNotClipWrapped`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.3/AudioNotClipWrapped) | error |  |
| [`ST2067-2:2020:5.3.3/AudioNotClipWrapped`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.3/AudioNotClipWrapped) | error |  |
| [`ST2067-2:2013:5.3.6.5/RFC5646SpokenLanguageMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.5/RFC5646SpokenLanguageMissing) | warning |  |
| [`ST2067-2:2016:5.3.6.5/RFC5646SpokenLanguageMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.5/RFC5646SpokenLanguageMissing) | warning |  |
| [`ST2067-2:2020:5.3.6.5/RFC5646SpokenLanguageMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.5/RFC5646SpokenLanguageMissing) | warning |  |
| [`ST2067-2:2013:5.3.4.2/ChannelAssignmentMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.4.2/ChannelAssignmentMissing) | error |  |
| [`ST2067-2:2016:5.3.4.2/ChannelAssignmentMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.4.2/ChannelAssignmentMissing) | error |  |
| [`ST2067-2:2020:5.3.4.2/ChannelAssignmentMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.4.2/ChannelAssignmentMissing) | error |  |
| [`ST2067-2:2013:5.3.4.2/ChannelAssignmentNotMCA`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.4.2/ChannelAssignmentNotMCA) | error |  |
| [`ST2067-2:2016:5.3.4.2/ChannelAssignmentNotMCA`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.4.2/ChannelAssignmentNotMCA) | error |  |
| [`ST2067-2:2020:5.3.4.2/ChannelAssignmentNotMCA`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.4.2/ChannelAssignmentNotMCA) | error |  |
| [`ST2067-2:2013:5.3.6.5/SoundfieldGroupMissingMCATitle`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.5/SoundfieldGroupMissingMCATitle) | error |  |
| [`ST2067-2:2016:5.3.6.5/SoundfieldGroupMissingMCATitle`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.5/SoundfieldGroupMissingMCATitle) | error |  |
| [`ST2067-2:2020:5.3.6.5/SoundfieldGroupMissingMCATitle`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.5/SoundfieldGroupMissingMCATitle) | error |  |
| [`ST2067-2:2013:5.3.6.5/SoundfieldGroupMissingMCATitleVersion`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.5/SoundfieldGroupMissingMCATitleVersion) | error |  |
| [`ST2067-2:2016:5.3.6.5/SoundfieldGroupMissingMCATitleVersion`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.5/SoundfieldGroupMissingMCATitleVersion) | error |  |
| [`ST2067-2:2020:5.3.6.5/SoundfieldGroupMissingMCATitleVersion`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.5/SoundfieldGroupMissingMCATitleVersion) | error |  |
| [`ST2067-2:2013:5.3.6.5/SoundfieldGroupMissingMCAAudioContentKind`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.5/SoundfieldGroupMissingMCAAudioContentKind) | error |  |
| [`ST2067-2:2016:5.3.6.5/SoundfieldGroupMissingMCAAudioContentKind`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.5/SoundfieldGroupMissingMCAAudioContentKind) | error |  |
| [`ST2067-2:2020:5.3.6.5/SoundfieldGroupMissingMCAAudioContentKind`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.5/SoundfieldGroupMissingMCAAudioContentKind) | error |  |
| [`ST2067-2:2013:5.3.6.5/SoundfieldGroupMissingMCAAudioElementKind`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.5/SoundfieldGroupMissingMCAAudioElementKind) | error |  |
| [`ST2067-2:2016:5.3.6.5/SoundfieldGroupMissingMCAAudioElementKind`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.5/SoundfieldGroupMissingMCAAudioElementKind) | error |  |
| [`ST2067-2:2020:5.3.6.5/SoundfieldGroupMissingMCAAudioElementKind`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.5/SoundfieldGroupMissingMCAAudioElementKind) | error |  |
| [`ST2067-2:2013:5.3.6.5/MCATagNameMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.5/MCATagNameMissing) | error |  |
| [`ST2067-2:2016:5.3.6.5/MCATagNameMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.5/MCATagNameMissing) | error |  |
| [`ST2067-2:2020:5.3.6.5/MCATagNameMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.5/MCATagNameMissing) | error |  |
| [`ST2067-2:2013:5.3.6.5/GroupOfSoundfieldGroupsMissingMCATitle`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.5/GroupOfSoundfieldGroupsMissingMCATitle) | error |  |
| [`ST2067-2:2016:5.3.6.5/GroupOfSoundfieldGroupsMissingMCATitle`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.5/GroupOfSoundfieldGroupsMissingMCATitle) | error |  |
| [`ST2067-2:2020:5.3.6.5/GroupOfSoundfieldGroupsMissingMCATitle`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.5/GroupOfSoundfieldGroupsMissingMCATitle) | error |  |
| [`ST2067-2:2013:5.3.6.5/GroupOfSoundfieldGroupsMissingMCATitleVersion`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.5/GroupOfSoundfieldGroupsMissingMCATitleVersion) | error |  |
| [`ST2067-2:2016:5.3.6.5/GroupOfSoundfieldGroupsMissingMCATitleVersion`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.5/GroupOfSoundfieldGroupsMissingMCATitleVersion) | error |  |
| [`ST2067-2:2020:5.3.6.5/GroupOfSoundfieldGroupsMissingMCATitleVersion`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.5/GroupOfSoundfieldGroupsMissingMCATitleVersion) | error |  |
| [`ST2067-2:2013:5.3.6.5/GroupOfSoundfieldGroupsMissingMCAAudioContentKind`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.5/GroupOfSoundfieldGroupsMissingMCAAudioContentKind) | error |  |
| [`ST2067-2:2016:5.3.6.5/GroupOfSoundfieldGroupsMissingMCAAudioContentKind`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.5/GroupOfSoundfieldGroupsMissingMCAAudioContentKind) | error |  |
| [`ST2067-2:2020:5.3.6.5/GroupOfSoundfieldGroupsMissingMCAAudioContentKind`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.5/GroupOfSoundfieldGroupsMissingMCAAudioContentKind) | error |  |
| [`ST2067-2:2013:5.3.6.5/GroupOfSoundfieldGroupsMissingMCAAudioElementKind`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.5/GroupOfSoundfieldGroupsMissingMCAAudioElementKind) | error |  |
| [`ST2067-2:2016:5.3.6.5/GroupOfSoundfieldGroupsMissingMCAAudioElementKind`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.5/GroupOfSoundfieldGroupsMissingMCAAudioElementKind) | error |  |
| [`ST2067-2:2020:5.3.6.5/GroupOfSoundfieldGroupsMissingMCAAudioElementKind`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.5/GroupOfSoundfieldGroupsMissingMCAAudioElementKind) | error |  |
| [`ST2067-2:2013:6.2.1/AudioEssenceNotHomogeneous`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.2.1/AudioEssenceNotHomogeneous) | error |  |
| [`ST2067-2:2016:6.2.1/AudioEssenceNotHomogeneous`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.2.1/AudioEssenceNotHomogeneous) | error |  |
| [`ST2067-2:2020:6.2.1/AudioEssenceNotHomogeneous`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.2.1/AudioEssenceNotHomogeneous) | error |  |
| [`ST2067-2:2013:6.3.2/AudioVirtualTrackLabelsDiffer`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3.2/AudioVirtualTrackLabelsDiffer) | error |  |
| [`ST2067-2:2016:6.3.2/AudioVirtualTrackLabelsDiffer`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.2/AudioVirtualTrackLabelsDiffer) | error |  |
| [`ST2067-2:2020:6.3.2/AudioVirtualTrackLabelsDiffer`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.2/AudioVirtualTrackLabelsDiffer) | error |  |
| [`ST2067-2:2013:5.4.2/TimedTextUCSEncodingNotUTF8`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.2/TimedTextUCSEncodingNotUTF8) | error |  |
| [`ST2067-2:2016:4.3/TimedTextUCSEncodingNotUTF8`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:4.3/TimedTextUCSEncodingNotUTF8) | error |  |
| [`ST2067-2:2020:4.3/TimedTextUCSEncodingNotUTF8`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:4.3/TimedTextUCSEncodingNotUTF8) | error |  |
| [`ST2067-2:2016:5.4.2/TimedTextNamespaceNotIMSC`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.2/TimedTextNamespaceNotIMSC) | error |  |
| [`ST2067-2:2020:5.4.2/TimedTextNamespaceNotIMSC`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.2/TimedTextNamespaceNotIMSC) | error |  |
| [`ST2067-2:2013:5.4.5/TimedTextResourceMIMETypeUnsupported`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.5/TimedTextResourceMIMETypeUnsupported) | error |  |
| [`ST2067-2:2016:5.4.5/TimedTextResourceMIMETypeUnsupported`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.5/TimedTextResourceMIMETypeUnsupported) | error |  |
| [`ST2067-2:2020:5.4.5/TimedTextResourceMIMETypeUnsupported`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.5/TimedTextResourceMIMETypeUnsupported) | error |  |
| [`ST2067-2:2013:5.4.2/TimedTextMappingKindNot0x13`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.2/TimedTextMappingKindNot0x13) | error |  |
| [`ST2067-2:2016:5.4.2/TimedTextMappingKindNot0x13`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.2/TimedTextMappingKindNot0x13) | error |  |
| [`ST2067-2:2020:5.4.2/TimedTextMappingKindNot0x13`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.2/TimedTextMappingKindNot0x13) | error |  |
| [`ST2067-2:2013:5.4.2/TimedTextNotSingleElement`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.2/TimedTextNotSingleElement) | error |  |
| [`ST2067-2:2016:5.4.2/TimedTextNotSingleElement`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.2/TimedTextNotSingleElement) | error |  |
| [`ST2067-2:2020:5.4.2/TimedTextNotSingleElement`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.2/TimedTextNotSingleElement) | error |  |
| [`ST2067-2:2013:5.4.2/TimedTextIndexNotSingleEntry`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.2/TimedTextIndexNotSingleEntry) | error |  |
| [`ST2067-2:2016:5.4.2/TimedTextIndexNotSingleEntry`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.2/TimedTextIndexNotSingleEntry) | error |  |
| [`ST2067-2:2020:5.4.2/TimedTextIndexNotSingleEntry`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.2/TimedTextIndexNotSingleEntry) | error |  |
| [`ST2067-2:2020:5.4.1/TimedTextDataEssenceCodingPresent`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.1/TimedTextDataEssenceCodingPresent) | error |  |
| [`ST2067-2:2016:5.1.7/TopLevelFilePackageOriginNotZero`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.1.7/TopLevelFilePackageOriginNotZero) | error |  |
| [`ST2067-2:2020:5.1.7/TopLevelFilePackageOriginNotZero`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.1.7/TopLevelFilePackageOriginNotZero) | error |  |
| [`ST2067-2:2016:5.1.8/TopLevelFilePackageFiller`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.1.8/TopLevelFilePackageFiller) | error |  |
| [`ST2067-2:2020:5.1.8/TopLevelFilePackageFiller`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.1.8/TopLevelFilePackageFiller) | error |  |
| [`ST2067-2:2013:6.3.1/MainImageVirtualTrackCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3.1/MainImageVirtualTrackCount) | error |  |
| [`ST2067-2:2016:6.3.1/MainImageVirtualTrackCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.1/MainImageVirtualTrackCount) | error |  |
| [`ST2067-2:2020:6.3.1/MainImageVirtualTrackCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.1/MainImageVirtualTrackCount) | error |  |
| [`ST2067-2:2013:6.3.2/AudioVirtualTrackMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3.2/AudioVirtualTrackMissing) | error |  |
| [`ST2067-2:2016:6.3.2/AudioVirtualTrackMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.2/AudioVirtualTrackMissing) | error |  |
| [`ST2067-2:2013:5.1.6/TrackFileMediaType`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.1.6/TrackFileMediaType) | error |  |
| [`ST2067-2:2016:5.1.6/TrackFileMediaType`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.1.6/TrackFileMediaType) | error |  |
| [`ST2067-2:2020:5.1.6/TrackFileMediaType`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.1.6/TrackFileMediaType) | error |  |
| [`ST2067-2:2013:6.4/CompositionEditRateMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.4/CompositionEditRateMismatch) | error |  |
| [`ST2067-2:2016:6.4/CompositionEditRateMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.4/CompositionEditRateMismatch) | error |  |
| [`ST2067-2:2020:6.4/CompositionEditRateMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.4/CompositionEditRateMismatch) | error |  |
| [`ST2067-2:2013:6.3.1/MainImageEditRateMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3.1/MainImageEditRateMismatch) | error |  |
| [`ST2067-2:2016:6.3.1/MainImageEditRateMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.1/MainImageEditRateMismatch) | error |  |
| [`ST2067-2:2020:6.3.1/MainImageEditRateMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.1/MainImageEditRateMismatch) | error |  |
| [`ST2067-2:2013:6.3.2/AudioEditRateMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3.2/AudioEditRateMismatch) | error |  |
| [`ST2067-2:2016:6.3.2/AudioEditRateMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.2/AudioEditRateMismatch) | error |  |
| [`ST2067-2:2020:6.3.2/AudioEditRateMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.2/AudioEditRateMismatch) | error |  |
| [`ST2067-2:2013:6.7/ContentVersionMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.7/ContentVersionMissing) | error |  |
| [`ST2067-2:2016:6.7/ContentVersionMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.7/ContentVersionMissing) | error |  |
| [`ST2067-2:2013:5.3.5/ReferenceImageEditRateMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.5/ReferenceImageEditRateMissing) | error |  |
| [`ST2067-2:2016:5.3.5/ReferenceImageEditRateMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.5/ReferenceImageEditRateMissing) | warning |  |
| [`ST2067-2:2020:5.3.5/ReferenceImageEditRateMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.5/ReferenceImageEditRateMissing) | warning |  |
| [`ST2067-2:2013:5.3.5/ReferenceImageEditRateMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.5/ReferenceImageEditRateMismatch) | error |  |
| [`ST2067-2:2013:7.2/AssetIdPackageUidMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:7.2/AssetIdPackageUidMismatch) | error |  |
| [`ST2067-2:2016:7.3.1/AssetIdPackageUidMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:7.3.1/AssetIdPackageUidMismatch) | error |  |
| [`ST2067-2:2020:7.3.1/AssetIdPackageUidMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:7.3.1/AssetIdPackageUidMismatch) | error |  |
| [`ST2067-2:2013:6.5/TrackFileIdPackageUidMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.5/TrackFileIdPackageUidMismatch) | error |  |
| [`ST2067-2:2016:6.5/TrackFileIdPackageUidMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.5/TrackFileIdPackageUidMismatch) | error |  |
| [`ST2067-2:2020:6.5/TrackFileIdPackageUidMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.5/TrackFileIdPackageUidMismatch) | error |  |
| [`ST2067-2:2013:5.1.5/PackageUidForm`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.1.5/PackageUidForm) | error |  |
| [`ST2067-2:2016:5.1.5/PackageUidForm`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.1.5/PackageUidForm) | error |  |
| [`ST2067-2:2020:5.1.5/PackageUidForm`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.1.5/PackageUidForm) | error |  |
| [`ST2067-2:2013:4.2/UuidNotVersion4`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:4.2/UuidNotVersion4) | error |  |
| [`ST2067-2:2016:4.2/UuidNotVersion4`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:4.2/UuidNotVersion4) | error |  |
| [`ST2067-2:2020:4.2/UuidNotVersion4`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:4.2/UuidNotVersion4) | error |  |
| [`ST2067-2:2013:4.2/UuidNotRfc4122`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:4.2/UuidNotRfc4122) | error |  |
| [`ST2067-2:2016:4.2/UuidNotRfc4122`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:4.2/UuidNotRfc4122) | error |  |
| [`ST2067-2:2020:4.2/UuidNotRfc4122`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:4.2/UuidNotRfc4122) | error |  |
| [`ST2067-2:2016:7.3.1/AssetIdNotType5`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:7.3.1/AssetIdNotType5) | error |  |
| [`ST2067-2:2020:7.3.1/AssetIdNotType5`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:7.3.1/AssetIdNotType5) | error |  |
| [`ST2067-2:2020:5.3.4.1/SampleRateNotAudioSampleRate`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.4.1/SampleRateNotAudioSampleRate) | error |  |
| [`ST2067-2:2013:5.3.5/ReferenceAudioAlignmentLevelMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.5/ReferenceAudioAlignmentLevelMissing) | warning |  |
| [`ST2067-2:2016:5.3.5/ReferenceAudioAlignmentLevelMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.5/ReferenceAudioAlignmentLevelMissing) | warning |  |
| [`ST2067-2:2020:5.3.5/ReferenceAudioAlignmentLevelMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.5/ReferenceAudioAlignmentLevelMissing) | warning |  |
| [`ST2067-2:2013:5.3.6.4/GroupOfSoundfieldGroupsLabelCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.4/GroupOfSoundfieldGroupsLabelCount) | error |  |
| [`ST2067-2:2016:5.3.6.4/GroupOfSoundfieldGroupsLabelCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.4/GroupOfSoundfieldGroupsLabelCount) | error |  |
| [`ST2067-2:2020:5.3.6.4/GroupOfSoundfieldGroupsLabelCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.4/GroupOfSoundfieldGroupsLabelCount) | error |  |
| [`ST2067-2:2013:5.3.6.2/MCAChannelIDConflict`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.2/MCAChannelIDConflict) | error |  |
| [`ST2067-2:2016:5.3.6.2/MCAChannelIDConflict`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.2/MCAChannelIDConflict) | error |  |
| [`ST2067-2:2020:5.3.6.2/MCAChannelIDConflict`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.2/MCAChannelIDConflict) | error |  |
| [`ST2067-2:2013:6.6/SegmentShorterThanOneFrame`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.6/SegmentShorterThanOneFrame) | error |  |
| [`ST2067-2:2016:6.6/SegmentShorterThanOneFrame`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.6/SegmentShorterThanOneFrame) | error |  |
| [`ST2067-2:2020:6.6/SegmentShorterThanOneFrame`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.6/SegmentShorterThanOneFrame) | error |  |
| [`ST2067-2:2016:6.3.6/MainMarkerVirtualTrackCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.6/MainMarkerVirtualTrackCount) | error |  |
| [`ST2067-2:2020:6.3.6/MainMarkerVirtualTrackCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.6/MainMarkerVirtualTrackCount) | error |  |
| [`ST2067-2:2016:6.3.5/CDPParentTrackIdNotTimedText`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.5/CDPParentTrackIdNotTimedText) | error |  |
| [`ST2067-2:2020:6.3.5/CDPParentTrackIdNotTimedText`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.5/CDPParentTrackIdNotTimedText) | error |  |
| [`ST2067-2:2016:6.3.5/CDPVirtualTrackCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.5/CDPVirtualTrackCount) | error |  |
| [`ST2067-2:2020:6.3.5/CDPVirtualTrackCount`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.5/CDPVirtualTrackCount) | error |  |
| [`ST2067-2:2013:5.5/AncillaryDataContainerLabel`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.5/AncillaryDataContainerLabel) | error |  |
| [`ST2067-2:2016:5.5/AncillaryDataContainerLabel`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.5/AncillaryDataContainerLabel) | error |  |
| [`ST2067-2:2020:5.5/AncillaryDataContainerLabel`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.5/AncillaryDataContainerLabel) | error |  |
| [`ST2067-2:2013:5.5/AncillaryElementMalformed`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.5/AncillaryElementMalformed) | error |  |
| [`ST2067-2:2016:5.5/AncillaryElementMalformed`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.5/AncillaryElementMalformed) | error |  |
| [`ST2067-2:2020:5.5/AncillaryElementMalformed`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.5/AncillaryElementMalformed) | error |  |
| [`ST2067-2:2016:5.6/CDPTrackFileNonCdpPacket`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.6/CDPTrackFileNonCdpPacket) | error |  |
| [`ST2067-2:2020:5.6/CDPTrackFileNonCdpPacket`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.6/CDPTrackFileNonCdpPacket) | error |  |
| [`ST2067-2:2013:6.3.4/AncillaryResourceNotAncillaryTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3.4/AncillaryResourceNotAncillaryTrackFile) | error |  |
| [`ST2067-2:2016:6.3.4/AncillaryResourceNotAncillaryTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.4/AncillaryResourceNotAncillaryTrackFile) | error |  |
| [`ST2067-2:2020:6.3.4/AncillaryResourceNotAncillaryTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.4/AncillaryResourceNotAncillaryTrackFile) | error |  |
| [`ST2067-2:2016:6.3.5/CDPResourceNotAncillaryTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.5/CDPResourceNotAncillaryTrackFile) | error |  |
| [`ST2067-2:2020:6.3.5/CDPResourceNotAncillaryTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.5/CDPResourceNotAncillaryTrackFile) | error |  |
| [`ST2067-2:2013:6.3.3/TimedTextResourceNotTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3.3/TimedTextResourceNotTrackFile) | error |  |
| [`ST2067-2:2016:6.3.3/TimedTextResourceNotTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.3/TimedTextResourceNotTrackFile) | error |  |
| [`ST2067-2:2020:6.3.3/TimedTextResourceNotTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.3/TimedTextResourceNotTrackFile) | error |  |
| [`ST2067-2:2013:D/StereoResourceTiming`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:D/StereoResourceTiming) | error |  |
| [`ST2067-2:2016:D/StereoResourceTiming`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:D/StereoResourceTiming) | error |  |
| [`ST2067-2:2020:C/StereoResourceTiming`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:C/StereoResourceTiming) | error |  |
| [`ST2067-2:2013:D/StereoEyesSameTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:D/StereoEyesSameTrackFile) | error |  |
| [`ST2067-2:2016:D/StereoEyesSameTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:D/StereoEyesSameTrackFile) | error |  |
| [`ST2067-2:2020:C/StereoEyesSameTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:C/StereoEyesSameTrackFile) | error |  |
| [`ST2067-2:2013:D/StereoTrackFileBothEyes`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:D/StereoTrackFileBothEyes) | error |  |
| [`ST2067-2:2016:D/StereoTrackFileBothEyes`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:D/StereoTrackFileBothEyes) | error |  |
| [`ST2067-2:2020:C/StereoTrackFileBothEyes`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:C/StereoTrackFileBothEyes) | error |  |
| [`ST2067-2:2016:7.3.3/PackingListGroupIdPresent`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:7.3.3/PackingListGroupIdPresent) | warning |  |
| [`ST2067-2:2020:7.3.3/PackingListGroupIdPresent`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:7.3.3/PackingListGroupIdPresent) | warning |  |
| [`ST2067-2:2020:5.4.6/FontMediaTypeLegacy`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.6/FontMediaTypeLegacy) | info |  |
| [`ST2067-2:2013:H/ActiveAreaOutsideDisplay`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:H/ActiveAreaOutsideDisplay) | error |  |
| [`ST2067-2:2016:H/ActiveAreaOutsideDisplay`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:H/ActiveAreaOutsideDisplay) | error |  |
| [`ST2067-2:2020:G/ActiveAreaOutsideDisplay`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:G/ActiveAreaOutsideDisplay) | error |  |
| [`ST2067-2:2013:H/ActiveAreaOffsetNegative`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:H/ActiveAreaOffsetNegative) | error |  |
| [`ST2067-2:2016:H/ActiveAreaOffsetNegative`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:H/ActiveAreaOffsetNegative) | error |  |
| [`ST2067-2:2020:G/ActiveAreaOffsetNegative`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:G/ActiveAreaOffsetNegative) | error |  |
| [`ST2067-2:2016:5.2.4/FrameIntegrityCipherAlgorithm`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.2.4/FrameIntegrityCipherAlgorithm) | error |  |
| [`ST2067-2:2020:5.2.4/FrameIntegrityCipherAlgorithm`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.2.4/FrameIntegrityCipherAlgorithm) | error |  |
| [`ST2067-2:2016:5.2.4/FrameIntegrityMicAlgorithm`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.2.4/FrameIntegrityMicAlgorithm) | error |  |
| [`ST2067-2:2020:5.2.4/FrameIntegrityMicAlgorithm`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.2.4/FrameIntegrityMicAlgorithm) | error |  |
| [`ST2067-2:2016:5.2.4/FrameIntegrityKeyId`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.2.4/FrameIntegrityKeyId) | error |  |
| [`ST2067-2:2020:5.2.4/FrameIntegrityKeyId`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.2.4/FrameIntegrityKeyId) | error |  |
| [`ST2067-2:2013:5.1.3/BodyPartitionSpacing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.1.3/BodyPartitionSpacing) | error |  |
| [`ST2067-2:2016:5.1.3/BodyPartitionSpacing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.1.3/BodyPartitionSpacing) | error |  |
| [`ST2067-2:2020:5.1.3/BodyPartitionSpacing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.1.3/BodyPartitionSpacing) | error |  |
| [`ST2067-2:2013:5.1.4/IndexPartitionNotFollowing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.1.4/IndexPartitionNotFollowing) | error |  |
| [`ST2067-2:2016:5.1.4/IndexPartitionNotFollowing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.1.4/IndexPartitionNotFollowing) | error |  |
| [`ST2067-2:2020:5.1.4/IndexPartitionNotFollowing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.1.4/IndexPartitionNotFollowing) | error |  |
| [`ST2067-2:2013:4.3/XmlDocumentNotUtf8`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:4.3/XmlDocumentNotUtf8) | error |  |
| [`ST2067-2:2016:4.3/XmlDocumentNotUtf8`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:4.3/XmlDocumentNotUtf8) | error |  |
| [`ST2067-2:2020:4.3/XmlDocumentNotUtf8`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:4.3/XmlDocumentNotUtf8) | error |  |
| [`ST2067-2:2013:5.4.3/TimedTextResourceIdMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.3/TimedTextResourceIdMissing) | error |  |
| [`ST2067-2:2013:5.4.3/TimedTextResourceIdMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.3/TimedTextResourceIdMismatch) | error |  |
| [`ST2067-2:2016:5.4.3/TimedTextResourceIdMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.3/TimedTextResourceIdMismatch) | error |  |
| [`ST2067-2:2020:5.4.3/TimedTextResourceIdMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.3/TimedTextResourceIdMismatch) | error |  |
| [`ST2067-2:2013:5.4.3/TimedTextRootLanguage`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.3/TimedTextRootLanguage) | error |  |
| [`ST2067-2:2016:5.4.3/TimedTextRootLanguage`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.3/TimedTextRootLanguage) | error |  |
| [`ST2067-2:2020:5.4.3/TimedTextRootLanguage`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.3/TimedTextRootLanguage) | error |  |
| [`ST2067-2:2013:5.4.4/TimedTextLanguageNotListed`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.4/TimedTextLanguageNotListed) | error |  |
| [`ST2067-2:2016:5.4.4/TimedTextLanguageNotListed`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.4/TimedTextLanguageNotListed) | error |  |
| [`ST2067-2:2020:5.4.4/TimedTextLanguageNotListed`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.4/TimedTextLanguageNotListed) | error |  |
| [`ST2067-2:2013:5.4.4/TimedTextSpanLanguageNotListed`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.4/TimedTextSpanLanguageNotListed) | warning |  |
| [`ST2067-2:2016:5.4.4/TimedTextSpanLanguageNotListed`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.4/TimedTextSpanLanguageNotListed) | warning |  |
| [`ST2067-2:2020:5.4.4/TimedTextSpanLanguageNotListed`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.4/TimedTextSpanLanguageNotListed) | warning |  |
| [`ST2067-2:2013:5.4.4/TimedTextListedLanguageUnused`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.4/TimedTextListedLanguageUnused) | warning |  |
| [`ST2067-2:2016:5.4.4/TimedTextListedLanguageUnused`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.4/TimedTextListedLanguageUnused) | warning |  |
| [`ST2067-2:2020:5.4.4/TimedTextListedLanguageUnused`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.4/TimedTextListedLanguageUnused) | warning |  |
| [`ST2067-2:2020:5.4.5/TimedTextImageNotSrgb`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.5/TimedTextImageNotSrgb) | error |  |
| [`ST2067-2:2013:5.4.5/TimedTextImageResourceMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.5/TimedTextImageResourceMissing) | error |  |
| [`ST2067-2:2016:5.4.5/TimedTextImageResourceMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.5/TimedTextImageResourceMissing) | error |  |
| [`ST2067-2:2020:5.4.5/TimedTextImageResourceMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.5/TimedTextImageResourceMissing) | error |  |
| [`ST2067-2:2013:5.4.6/TimedTextFontResourceMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.6/TimedTextFontResourceMissing) | error |  |
| [`ST2067-2:2016:5.4.6/TimedTextFontResourceMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.6/TimedTextFontResourceMissing) | error |  |
| [`ST2067-2:2020:5.4.6/TimedTextFontResourceMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.6/TimedTextFontResourceMissing) | error |  |
| [`ST2067-2:2013:5.4.5/TimedTextImageUriDuplicate`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.5/TimedTextImageUriDuplicate) | error |  |
| [`ST2067-2:2016:5.4.5/TimedTextImageUriDuplicate`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.5/TimedTextImageUriDuplicate) | error |  |
| [`ST2067-2:2013:5.4.5/TimedTextImageNotPng`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.5/TimedTextImageNotPng) | error |  |
| [`ST2067-2:2016:5.4.5/TimedTextImageNotPng`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.5/TimedTextImageNotPng) | error |  |
| [`ST2067-2:2020:5.4.6/TimedTextFontNotOpenType`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.6/TimedTextFontNotOpenType) | error |  |
| [`ST2067-2:2013:6.3.1/StereoscopicTrackFileInMonoscopicResource`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3.1/StereoscopicTrackFileInMonoscopicResource) | error |  |
| [`ST2067-2:2016:6.3.1/StereoscopicTrackFileInMonoscopicResource`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.1/StereoscopicTrackFileInMonoscopicResource) | error |  |
| [`ST2067-2:2020:6.3.1/StereoscopicTrackFileInMonoscopicResource`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.1/StereoscopicTrackFileInMonoscopicResource) | error |  |
| [`ST2067-2:2013:6.3.1/MonoscopicResourceInStereoscopicComposition`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3.1/MonoscopicResourceInStereoscopicComposition) | warning |  |
| [`ST2067-2:2016:6.3.1/MonoscopicResourceInStereoscopicComposition`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.1/MonoscopicResourceInStereoscopicComposition) | warning |  |
| [`ST2067-2:2020:6.3.1/MonoscopicResourceInStereoscopicComposition`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.1/MonoscopicResourceInStereoscopicComposition) | warning |  |
| [`ST2067-2:2013:D/StereoEyeNotMonoscopic`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:D/StereoEyeNotMonoscopic) | error |  |
| [`ST2067-2:2016:D/StereoEyeNotMonoscopic`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:D/StereoEyeNotMonoscopic) | error |  |
| [`ST2067-2:2020:C/StereoEyeNotMonoscopic`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:C/StereoEyeNotMonoscopic) | error |  |
| [`ST2067-2:2016:7.3.1/AssetIdDocumentIdMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:7.3.1/AssetIdDocumentIdMismatch) | error |  |
| [`ST2067-2:2020:7.3.1/AssetIdDocumentIdMismatch`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:7.3.1/AssetIdDocumentIdMismatch) | error |  |
| [`ST2067-2:2013:6.3.1/MainImageResourceNotImageTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3.1/MainImageResourceNotImageTrackFile) | error |  |
| [`ST2067-2:2016:6.3.1/MainImageResourceNotImageTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.1/MainImageResourceNotImageTrackFile) | error |  |
| [`ST2067-2:2020:6.3.1/MainImageResourceNotImageTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.1/MainImageResourceNotImageTrackFile) | error |  |
| [`ST2067-2:2013:6.3.2/AudioResourceNotAudioTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3.2/AudioResourceNotAudioTrackFile) | error |  |
| [`ST2067-2:2016:6.3.2/AudioResourceNotAudioTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.2/AudioResourceNotAudioTrackFile) | error |  |
| [`ST2067-2:2020:6.3.2/AudioResourceNotAudioTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.2/AudioResourceNotAudioTrackFile) | error |  |
| [`ST2067-2:2013:6.3.3/TimedTextResourceNotTimedTextTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3.3/TimedTextResourceNotTimedTextTrackFile) | error |  |
| [`ST2067-2:2016:6.3.3/TimedTextResourceNotTimedTextTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.3/TimedTextResourceNotTimedTextTrackFile) | error |  |
| [`ST2067-2:2020:6.3.3/TimedTextResourceNotTimedTextTrackFile`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.3/TimedTextResourceNotTimedTextTrackFile) | error |  |
| [`ST2067-2:2013:6.3.3/TimedTextResourceDurationShort`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3.3/TimedTextResourceDurationShort) | error |  |
| [`ST2067-2:2016:6.3.3/TimedTextResourceDurationShort`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.3/TimedTextResourceDurationShort) | error |  |
| [`ST2067-2:2020:6.3.3/TimedTextResourceDurationShort`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.3/TimedTextResourceDurationShort) | error |  |
| [`ST2067-2:2013:6.3.3/TimedTextActiveWithoutEnd`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3.3/TimedTextActiveWithoutEnd) | warning |  |
| [`ST2067-2:2016:6.3.3/TimedTextActiveWithoutEnd`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.3.3/TimedTextActiveWithoutEnd) | warning |  |
| [`ST2067-2:2020:6.3.3/TimedTextActiveWithoutEnd`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.3.3/TimedTextActiveWithoutEnd) | warning |  |
| [`ST2067-2:2013:6.3.3/TimedTextNonMediaDurationShort`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.3.3/TimedTextNonMediaDurationShort) | warning |  |
| [`ST2067-2:2013:E/SparseTimedTextNotSingleResource`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:E/SparseTimedTextNotSingleResource) | warning |  |
| [`ST2067-2:2016:E/SparseTimedTextNotSingleResource`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:E/SparseTimedTextNotSingleResource) | warning |  |
| [`ST2067-2:2020:D/SparseTimedTextNotSingleResource`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:D/SparseTimedTextNotSingleResource) | warning |  |
| [`ST2067-2:2016:5.2.4/FrameIntegrityMicMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.2.4/FrameIntegrityMicMissing) | error |  |
| [`ST2067-2:2020:5.2.4/FrameIntegrityMicMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.2.4/FrameIntegrityMicMissing) | error |  |
| [`ST2067-2:2016:5.2.4/FrameIntegrityPlaintextOffset`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.2.4/FrameIntegrityPlaintextOffset) | error |  |
| [`ST2067-2:2020:5.2.4/FrameIntegrityPlaintextOffset`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.2.4/FrameIntegrityPlaintextOffset) | error |  |
| [`ST2067-2:2013:6.8/EssenceDescriptorSampleRateMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:6.8/EssenceDescriptorSampleRateMissing) | error |  |
| [`ST2067-2:2016:6.8/EssenceDescriptorSampleRateMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:6.8/EssenceDescriptorSampleRateMissing) | error |  |
| [`ST2067-2:2020:6.8/EssenceDescriptorSampleRateMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:6.8/EssenceDescriptorSampleRateMissing) | error |  |
| [`ST2067-2:2013:5.3.4.1/WaveBlockAlign`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.4.1/WaveBlockAlign) | error |  |
| [`ST2067-2:2016:5.3.4.1/WaveBlockAlign`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.4.1/WaveBlockAlign) | error |  |
| [`ST2067-2:2020:5.3.4.1/WaveBlockAlign`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.4.1/WaveBlockAlign) | error |  |
| [`ST2067-2:2013:5.3.4.1/WaveAverageBytesPerSecond`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.4.1/WaveAverageBytesPerSecond) | error |  |
| [`ST2067-2:2016:5.3.4.1/WaveAverageBytesPerSecond`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.4.1/WaveAverageBytesPerSecond) | error |  |
| [`ST2067-2:2020:5.3.4.1/WaveAverageBytesPerSecond`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.4.1/WaveAverageBytesPerSecond) | error |  |
| [`ST2067-2:2013:5.3.3/WaveClipLengthNotEightBytes`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.3/WaveClipLengthNotEightBytes) | error |  |
| [`ST2067-2:2016:5.3.3/WaveClipLengthNotEightBytes`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.3/WaveClipLengthNotEightBytes) | error |  |
| [`ST2067-2:2020:5.3.3/WaveClipLengthNotEightBytes`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.3/WaveClipLengthNotEightBytes) | error |  |
| [`ST2067-2:2013:5.3.3/WaveClipNotWholeSamples`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.3/WaveClipNotWholeSamples) | error |  |
| [`ST2067-2:2016:5.3.3/WaveClipNotWholeSamples`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.3/WaveClipNotWholeSamples) | error |  |
| [`ST2067-2:2020:5.3.3/WaveClipNotWholeSamples`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.3/WaveClipNotWholeSamples) | error |  |
| [`ST2067-2:2013:5.3.3/AudioElementNotClipWrapped`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.3/AudioElementNotClipWrapped) | error |  |
| [`ST2067-2:2016:5.3.3/AudioElementNotClipWrapped`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.3/AudioElementNotClipWrapped) | error |  |
| [`ST2067-2:2020:5.3.3/AudioElementNotClipWrapped`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.3/AudioElementNotClipWrapped) | error |  |
| [`ST2067-2:2013:5.3.3/SoundEssenceCodingNotPcm`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.3/SoundEssenceCodingNotPcm) | error |  |
| [`ST2067-2:2016:5.3.3/SoundEssenceCodingNotPcm`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.3/SoundEssenceCodingNotPcm) | error |  |
| [`ST2067-2:2020:5.3.3/SoundEssenceCodingNotPcm`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.3/SoundEssenceCodingNotPcm) | error |  |
| [`ST2067-2:2013:5.3.3/SoundEssenceCodingPresent`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.3/SoundEssenceCodingPresent) | warning |  |
| [`ST2067-2:2016:5.3.3/SoundEssenceCodingPresent`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.3/SoundEssenceCodingPresent) | warning |  |
| [`ST2067-2:2020:5.3.3/SoundEssenceCodingPresent`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.3/SoundEssenceCodingPresent) | warning |  |
| [`ST2067-2:2013:5.3.6.6/MCALabelNotPerTable8`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.6/MCALabelNotPerTable8) | error |  |
| [`ST2067-2:2016:5.3.6.6/MCALabelNotPerTable8`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.6/MCALabelNotPerTable8) | error |  |
| [`ST2067-2:2020:5.3.6.6/MCALabelNotPerTable8`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.6/MCALabelNotPerTable8) | error |  |
| [`ST2067-2:2013:5.3.6.6/SoundfieldGroupChannelNotMember`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.3.6.6/SoundfieldGroupChannelNotMember) | error |  |
| [`ST2067-2:2016:5.3.6.6/SoundfieldGroupChannelNotMember`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.3.6.6/SoundfieldGroupChannelNotMember) | error |  |
| [`ST2067-2:2020:5.3.6.6/SoundfieldGroupChannelNotMember`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.3.6.6/SoundfieldGroupChannelNotMember) | error |  |
| [`ST2067-2:2016:5.2.4/FrameIntegrityCipherKey`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.2.4/FrameIntegrityCipherKey) | error |  |
| [`ST2067-2:2020:5.2.4/FrameIntegrityCipherKey`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.2.4/FrameIntegrityCipherKey) | error |  |
| [`ST2067-2:2016:5.4.2/TimedTextImscProhibitedParameter`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.2/TimedTextImscProhibitedParameter) | error |  |
| [`ST2067-2:2020:5.4.2/TimedTextImscProhibitedParameter`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.2/TimedTextImscProhibitedParameter) | error |  |
| [`ST2067-2:2016:5.4.2/TimedTextImscParameterMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.2/TimedTextImscParameterMissing) | error |  |
| [`ST2067-2:2020:5.4.2/TimedTextImscParameterMissing`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.2/TimedTextImscParameterMissing) | error |  |
| [`ST2067-2:2016:5.4.2/TimedTextImscImageProfileText`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2016:5.4.2/TimedTextImscImageProfileText) | error |  |
| [`ST2067-2:2020:5.4.2/TimedTextImscImageProfileText`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2020:5.4.2/TimedTextImscImageProfileText) | error |  |
| [`ST2067-2:2013:5.4.2/TimedTextDocumentNotWellFormed`](/imferno/pr-329/reference/requirements/st2067-2#ST2067-2:2013:5.4.2/TimedTextDocumentNotWellFormed) | error |  |



## SMPTE ST 2067-3 — Composition Playlist

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2067-3:2013:6.1.18/SignatureDigestMismatch`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.1.18/SignatureDigestMismatch) | error |  |
| [`ST2067-3:2016:6.1.18/SignatureDigestMismatch`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.1.18/SignatureDigestMismatch) | error |  |
| [`ST2067-3:2020:6.1.18/SignatureDigestMismatch`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.1.18/SignatureDigestMismatch) | error |  |
| [`ST2067-3:2013:6.1.18/SignatureValueInvalid`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.1.18/SignatureValueInvalid) | error |  |
| [`ST2067-3:2016:6.1.18/SignatureValueInvalid`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.1.18/SignatureValueInvalid) | error |  |
| [`ST2067-3:2020:6.1.18/SignatureValueInvalid`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.1.18/SignatureValueInvalid) | error |  |
| [`ST2067-3:2013:6.1.17/SignerNotSigningCertificate`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.1.17/SignerNotSigningCertificate) | error |  |
| [`ST2067-3:2016:6.1.17/SignerNotSigningCertificate`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.1.17/SignerNotSigningCertificate) | error |  |
| [`ST2067-3:2020:6.1.17/SignerNotSigningCertificate`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.1.17/SignerNotSigningCertificate) | error |  |
| [`ST2067-3:2013:6.1.7/ContentTitleEmpty`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.1.7/ContentTitleEmpty) | error |  |
| [`ST2067-3:2016:6.1.7/ContentTitleEmpty`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.1.7/ContentTitleEmpty) | error |  |
| [`ST2067-3:2020:6.1.7/ContentTitleEmpty`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.1.7/ContentTitleEmpty) | error |  |
| [`ST2067-3:2013:6.10/ResourceListEmpty`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.10/ResourceListEmpty) | error |  |
| [`ST2067-3:2016:6.10/ResourceListEmpty`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.10/ResourceListEmpty) | error |  |
| [`ST2067-3:2020:6.10/ResourceListEmpty`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.10/ResourceListEmpty) | error |  |
| [`ST2067-3:2013:6.1.8/ContentKindUnknown`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.1.8/ContentKindUnknown) | error |  |
| [`ST2067-3:2016:6.1.8/ContentKindUnknown`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.1.8/ContentKindUnknown) | error |  |
| [`ST2067-3:2020:6.1.8/ContentKindUnknown`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.1.8/ContentKindUnknown) | error |  |
| [`ST2067-3:2013:6.12.1/SourceEncodingNoEssenceDescriptorList`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.12.1/SourceEncodingNoEssenceDescriptorList) | error |  |
| [`ST2067-3:2016:6.12.1/SourceEncodingNoEssenceDescriptorList`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.12.1/SourceEncodingNoEssenceDescriptorList) | error |  |
| [`ST2067-3:2020:6.12.1/SourceEncodingNoEssenceDescriptorList`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.12.1/SourceEncodingNoEssenceDescriptorList) | error |  |
| [`ST2067-3:2013:6.12.1/SourceEncodingUnresolved`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.12.1/SourceEncodingUnresolved) | error |  |
| [`ST2067-3:2016:6.12.1/SourceEncodingUnresolved`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.12.1/SourceEncodingUnresolved) | error |  |
| [`ST2067-3:2020:6.12.1/SourceEncodingUnresolved`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.12.1/SourceEncodingUnresolved) | error |  |
| [`ST2067-3:2013:6.1/EssenceDescriptorListEmpty`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.1/EssenceDescriptorListEmpty) | error |  |
| [`ST2067-3:2016:6.1/EssenceDescriptorListEmpty`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.1/EssenceDescriptorListEmpty) | error |  |
| [`ST2067-3:2020:6.1/EssenceDescriptorListEmpty`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.1/EssenceDescriptorListEmpty) | error |  |
| [`ST2067-3:2013:6.1/ContentVersionListEmpty`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.1/ContentVersionListEmpty) | error |  |
| [`ST2067-3:2016:6.1/ContentVersionListEmpty`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.1/ContentVersionListEmpty) | error |  |
| [`ST2067-3:2020:6.1/ContentVersionListEmpty`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.1/ContentVersionListEmpty) | error |  |
| [`ST2067-3:2013:6.8.1/ContentVersionIdInvalid`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.8.1/ContentVersionIdInvalid) | error |  |
| [`ST2067-3:2016:6.8.1/ContentVersionIdInvalid`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.8.1/ContentVersionIdInvalid) | error |  |
| [`ST2067-3:2020:6.8.1/ContentVersionIdInvalid`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.8.1/ContentVersionIdInvalid) | error |  |
| [`ST2067-3:2013:6.8/ContentVersionLabelTextMissing`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.8/ContentVersionLabelTextMissing) | error |  |
| [`ST2067-3:2016:6.8/ContentVersionLabelTextMissing`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.8/ContentVersionLabelTextMissing) | error |  |
| [`ST2067-3:2020:6.8/ContentVersionLabelTextMissing`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.8/ContentVersionLabelTextMissing) | error |  |
| [`ST2067-3:2013:6.5.2/LocaleLanguageTagInvalid`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.5.2/LocaleLanguageTagInvalid) | error |  |
| [`ST2067-3:2016:6.5.2/LocaleLanguageTagInvalid`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.5.2/LocaleLanguageTagInvalid) | error |  |
| [`ST2067-3:2020:6.5.2/LocaleLanguageTagInvalid`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.5.2/LocaleLanguageTagInvalid) | error |  |
| [`ST2067-3:2013:6.9.3/TrackIdNotUnique`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.9.3/TrackIdNotUnique) | error |  |
| [`ST2067-3:2016:6.9.3/TrackIdNotUnique`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.9.3/TrackIdNotUnique) | error |  |
| [`ST2067-3:2020:6.9.3/TrackIdNotUnique`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.9.3/TrackIdNotUnique) | error |  |
| [`ST2067-3:2013:6.13/MarkerOffsetOutOfRange`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.13/MarkerOffsetOutOfRange) | error |  |
| [`ST2067-3:2016:6.13/MarkerOffsetOutOfRange`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.13/MarkerOffsetOutOfRange) | error |  |
| [`ST2067-3:2020:6.13/MarkerOffsetOutOfRange`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.13/MarkerOffsetOutOfRange) | error |  |
| [`ST2067-3:2013:6.14.2/MarkerLabelUnknown`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.14.2/MarkerLabelUnknown) | error |  |
| [`ST2067-3:2016:6.14.1.2/MarkerLabelUnknown`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.14.1.2/MarkerLabelUnknown) | error |  |
| [`ST2067-3:2020:6.14.1.2/MarkerLabelUnknown`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.14.1.2/MarkerLabelUnknown) | error |  |
| [`ST2067-3:2013:7.2/SegmentDuration`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:7.2/SegmentDuration) | error |  |
| [`ST2067-3:2016:7.2/SegmentDuration`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:7.2/SegmentDuration) | error |  |
| [`ST2067-3:2020:7.2/SegmentDuration`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:7.2/SegmentDuration) | error |  |
| [`ST2067-3:2013:6.1.9/ContentVersionIdDuplicate`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.1.9/ContentVersionIdDuplicate) | error |  |
| [`ST2067-3:2016:6.1.9/ContentVersionIdDuplicate`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.1.9/ContentVersionIdDuplicate) | error |  |
| [`ST2067-3:2020:6.1.9/ContentVersionIdDuplicate`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.1.9/ContentVersionIdDuplicate) | error |  |
| [`ST2067-3:2013:7.3/SegmentDurationIntegerEditUnits`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:7.3/SegmentDurationIntegerEditUnits) | error |  |
| [`ST2067-3:2016:7.3/SegmentDurationIntegerEditUnits`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:7.3/SegmentDurationIntegerEditUnits) | error |  |
| [`ST2067-3:2020:7.3/SegmentDurationIntegerEditUnits`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:7.3/SegmentDurationIntegerEditUnits) | error |  |
| [`ST2067-3:2013:6.9.1/UniqueSegmentId`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.9.1/UniqueSegmentId) | error |  |
| [`ST2067-3:2016:6.9.1/UniqueSegmentId`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.9.1/UniqueSegmentId) | error |  |
| [`ST2067-3:2020:6.9.1/UniqueSegmentId`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.9.1/UniqueSegmentId) | error |  |
| [`ST2067-3:2013:6.7.1/UniqueEssenceDescriptorId`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.7.1/UniqueEssenceDescriptorId) | error |  |
| [`ST2067-3:2016:6.7.1/UniqueEssenceDescriptorId`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.7.1/UniqueEssenceDescriptorId) | error |  |
| [`ST2067-3:2020:6.7.1/UniqueEssenceDescriptorId`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.7.1/UniqueEssenceDescriptorId) | error |  |
| [`ST2067-3:2013:6.11.1/UniqueResourceId`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.11.1/UniqueResourceId) | error |  |
| [`ST2067-3:2016:6.11.1/UniqueResourceId`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.11.1/UniqueResourceId) | error |  |
| [`ST2067-3:2020:6.11.1/UniqueResourceId`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.11.1/UniqueResourceId) | error |  |
| [`ST2067-3:2013:6.11.6/EntryPoint`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.11.6/EntryPoint) | error |  |
| [`ST2067-3:2016:6.11.6/EntryPoint`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.11.6/EntryPoint) | error |  |
| [`ST2067-3:2020:6.11.6/EntryPoint`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.11.6/EntryPoint) | error |  |
| [`ST2067-3:2013:6.11.6/ResourceDuration`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.11.6/ResourceDuration) | error |  |
| [`ST2067-3:2016:6.11.6/ResourceDuration`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.11.6/ResourceDuration) | error |  |
| [`ST2067-3:2020:6.11.6/ResourceDuration`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.11.6/ResourceDuration) | error |  |
| [`ST2067-3:2013:6.11/RepeatCount`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.11/RepeatCount) | error |  |
| [`ST2067-3:2016:6.11/RepeatCount`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.11/RepeatCount) | error |  |
| [`ST2067-3:2020:6.11/RepeatCount`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.11/RepeatCount) | error |  |
| [`ST2067-3:2013:6.12/TrackFileId`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.12/TrackFileId) | error |  |
| [`ST2067-3:2016:6.12/TrackFileId`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.12/TrackFileId) | error |  |
| [`ST2067-3:2020:6.12/TrackFileId`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.12/TrackFileId) | error |  |
| [`ST2067-3:2013:6.12/SourceEncodingMissing`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.12/SourceEncodingMissing) | error |  |
| [`ST2067-3:2016:6.12/SourceEncodingMissing`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.12/SourceEncodingMissing) | error |  |
| [`ST2067-3:2020:6.12/SourceEncodingMissing`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.12/SourceEncodingMissing) | error |  |
| [`ST2067-3:2013:6.9.3/VirtualTrackContinuity`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.9.3/VirtualTrackContinuity) | error |  |
| [`ST2067-3:2016:6.9.3/VirtualTrackContinuity`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.9.3/VirtualTrackContinuity) | error |  |
| [`ST2067-3:2020:6.9.3/VirtualTrackContinuity`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.9.3/VirtualTrackContinuity) | error |  |
| [`ST2067-3:2013:6.9.3/VirtualTrackSequenceKind`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.9.3/VirtualTrackSequenceKind) | error |  |
| [`ST2067-3:2016:6.9.3/VirtualTrackSequenceKind`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.9.3/VirtualTrackSequenceKind) | error |  |
| [`ST2067-3:2020:6.9.3/VirtualTrackSequenceKind`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.9.3/VirtualTrackSequenceKind) | error |  |
| [`ST2067-3:2013:6.9.3/ExtensionSequenceNotSequenceType`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.9.3/ExtensionSequenceNotSequenceType) | error |  |
| [`ST2067-3:2016:6.9.3/ExtensionSequenceNotSequenceType`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.9.3/ExtensionSequenceNotSequenceType) | error |  |
| [`ST2067-3:2020:6.9.3/ExtensionSequenceNotSequenceType`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.9.3/ExtensionSequenceNotSequenceType) | error |  |
| [`ST2067-3:2013:6.10/ResourceTypeMixed`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.10/ResourceTypeMixed) | error |  |
| [`ST2067-3:2016:6.10/ResourceTypeMixed`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.10/ResourceTypeMixed) | error |  |
| [`ST2067-3:2020:6.10/ResourceTypeMixed`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.10/ResourceTypeMixed) | error |  |
| [`ST2067-3:2013:6.9.3.1/MarkerSequenceResourceType`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.9.3.1/MarkerSequenceResourceType) | error |  |
| [`ST2067-3:2016:6.9.3.1/MarkerSequenceResourceType`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.9.3.1/MarkerSequenceResourceType) | error |  |
| [`ST2067-3:2020:6.9.3.1/MarkerSequenceResourceType`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.9.3.1/MarkerSequenceResourceType) | error |  |
| [`ST2067-3:2013:6.1.10.1/DanglingEssenceDescriptor`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.1.10.1/DanglingEssenceDescriptor) | error |  |
| [`ST2067-3:2016:6.1.10.1/DanglingEssenceDescriptor`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.1.10.1/DanglingEssenceDescriptor) | error |  |
| [`ST2067-3:2020:6.1.10.1/DanglingEssenceDescriptor`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.1.10.1/DanglingEssenceDescriptor) | error |  |
| [`ST2067-3:2013:5.3/CplMediaType`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:5.3/CplMediaType) | error |  |
| [`ST2067-3:2016:5.3/CplMediaType`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:5.3/CplMediaType) | error |  |
| [`ST2067-3:2020:5.3/CplMediaType`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:5.3/CplMediaType) | error |  |
| [`ST2067-3:2013:6.10.1/UniqueSequenceId`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.10.1/UniqueSequenceId) | error |  |
| [`ST2067-3:2016:6.10.1/UniqueSequenceId`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.10.1/UniqueSequenceId) | error |  |
| [`ST2067-3:2020:6.10.1/UniqueSequenceId`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.10.1/UniqueSequenceId) | error |  |
| [`ST2067-3:2013:6.5.4/ContentMaturityRatingAgencyDuplicate`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.5.4/ContentMaturityRatingAgencyDuplicate) | error |  |
| [`ST2067-3:2016:6.5.4/ContentMaturityRatingAgencyDuplicate`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.5.4/ContentMaturityRatingAgencyDuplicate) | error |  |
| [`ST2067-3:2020:6.5.4/ContentMaturityRatingAgencyDuplicate`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.5.4/ContentMaturityRatingAgencyDuplicate) | error |  |
| [`ST2067-3:2013:6.6.1/ContentMaturityRatingAgencyEmpty`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.6.1/ContentMaturityRatingAgencyEmpty) | error |  |
| [`ST2067-3:2016:6.6.1/ContentMaturityRatingAgencyEmpty`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.6.1/ContentMaturityRatingAgencyEmpty) | error |  |
| [`ST2067-3:2020:6.6.1/ContentMaturityRatingAgencyEmpty`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.6.1/ContentMaturityRatingAgencyEmpty) | error |  |
| [`ST2067-3:2013:6.5.3/LocaleRegionInvalid`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.5.3/LocaleRegionInvalid) | error |  |
| [`ST2067-3:2016:6.5.3/LocaleRegionInvalid`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.5.3/LocaleRegionInvalid) | error |  |
| [`ST2067-3:2020:6.5.3/LocaleRegionInvalid`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.5.3/LocaleRegionInvalid) | error |  |
| [`ST2067-3:2013:6.1.17/SignerWithoutSignature`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.1.17/SignerWithoutSignature) | error |  |
| [`ST2067-3:2016:6.1.17/SignerWithoutSignature`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.1.17/SignerWithoutSignature) | error |  |
| [`ST2067-3:2020:6.1.17/SignerWithoutSignature`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.1.17/SignerWithoutSignature) | error |  |
| [`ST2067-3:2013:6.1.18/SignatureWithoutSigner`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.1.18/SignatureWithoutSigner) | error |  |
| [`ST2067-3:2016:6.1.18/SignatureWithoutSigner`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.1.18/SignatureWithoutSigner) | error |  |
| [`ST2067-3:2020:6.1.18/SignatureWithoutSigner`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.1.18/SignatureWithoutSigner) | error |  |
| [`ST2067-3:2016:6.12.4/HashAlgorithmMissing`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.12.4/HashAlgorithmMissing) | warning |  |
| [`ST2067-3:2020:6.12.5/HashAlgorithmMissing`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.12.5/HashAlgorithmMissing) | error |  |
| [`ST2067-3:2020:6.12.5/HashAlgorithmWithoutHash`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.12.5/HashAlgorithmWithoutHash) | error |  |
| [`ST2067-3:2016:6.12.4/ResourceHashMismatch`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.12.4/ResourceHashMismatch) | error |  |
| [`ST2067-3:2020:6.12.4/ResourceHashMismatch`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.12.4/ResourceHashMismatch) | error |  |
| [`ST2067-3:2013:6.12.4/ResourceHashLength`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.12.4/ResourceHashLength) | error |  |
| [`ST2067-3:2013:5.2/CplNotUtf8`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:5.2/CplNotUtf8) | error |  |
| [`ST2067-3:2016:5.2/CplNotUtf8`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:5.2/CplNotUtf8) | error |  |
| [`ST2067-3:2020:5.2/CplNotUtf8`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:5.2/CplNotUtf8) | error |  |
| [`ST2067-3:2013:6.1.17/SignerX509Data`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.1.17/SignerX509Data) | error |  |
| [`ST2067-3:2016:6.1.17/SignerX509Data`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.1.17/SignerX509Data) | error |  |
| [`ST2067-3:2020:6.1.17/SignerX509Data`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.1.17/SignerX509Data) | error |  |
| [`ST2067-3:2013:6.2.1.2/TimecodeRateMismatch`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.2.1.2/TimecodeRateMismatch) | warning |  |
| [`ST2067-3:2016:6.2.1.2/TimecodeRateMismatch`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.2.1.2/TimecodeRateMismatch) | warning |  |
| [`ST2067-3:2020:6.2.1.2/TimecodeRateMismatch`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.2.1.2/TimecodeRateMismatch) | warning |  |
| [`ST2067-3:2013:8/TimecodeStartAddressOutOfRange`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:8/TimecodeStartAddressOutOfRange) | error |  |
| [`ST2067-3:2016:8/TimecodeStartAddressOutOfRange`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:8/TimecodeStartAddressOutOfRange) | error |  |
| [`ST2067-3:2020:8/TimecodeStartAddressOutOfRange`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:8/TimecodeStartAddressOutOfRange) | error |  |
| [`ST2067-3:2013:8/TimecodeStartAddressDropped`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:8/TimecodeStartAddressDropped) | error |  |
| [`ST2067-3:2016:8/TimecodeStartAddressDropped`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:8/TimecodeStartAddressDropped) | error |  |
| [`ST2067-3:2020:8/TimecodeStartAddressDropped`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:8/TimecodeStartAddressDropped) | error |  |
| [`ST2067-3:2013:8/TimecodeStartAddressDroppedPair`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:8/TimecodeStartAddressDroppedPair) | warning |  |
| [`ST2067-3:2016:8/TimecodeStartAddressDroppedPair`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:8/TimecodeStartAddressDroppedPair) | warning |  |
| [`ST2067-3:2020:8/TimecodeStartAddressDroppedPair`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:8/TimecodeStartAddressDroppedPair) | warning |  |
| [`ST2067-3:2013:6.12.3/KeyIdMissing`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.12.3/KeyIdMissing) | error |  |
| [`ST2067-3:2016:6.12.3/KeyIdMissing`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.12.3/KeyIdMissing) | error |  |
| [`ST2067-3:2020:6.12.3/KeyIdMissing`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.12.3/KeyIdMissing) | error |  |
| [`ST2067-3:2013:6.1.12/CompositionEditRateZero`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.1.12/CompositionEditRateZero) | error |  |
| [`ST2067-3:2016:6.1.12/CompositionEditRateZero`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.1.12/CompositionEditRateZero) | error |  |
| [`ST2067-3:2020:6.1.12/CompositionEditRateZero`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.1.12/CompositionEditRateZero) | error |  |
| [`ST2067-3:2013:6.11.3/ResourceEditRateZero`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2013:6.11.3/ResourceEditRateZero) | error |  |
| [`ST2067-3:2016:6.11.3/ResourceEditRateZero`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2016:6.11.3/ResourceEditRateZero) | error |  |
| [`ST2067-3:2020:6.11.3/ResourceEditRateZero`](/imferno/pr-329/reference/requirements/st2067-3#ST2067-3:2020:6.11.3/ResourceEditRateZero) | error |  |



## SMPTE ST 2067-5 — Essence Component

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2067-5:2013:5.2.1/OperationalPatternQualifier`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.2.1/OperationalPatternQualifier) | error |  |
| [`ST2067-5:2020:5.2.1/OperationalPatternQualifier`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.2.1/OperationalPatternQualifier) | error |  |
| [`ST2067-5:2013:5.2.5/KagSizeNotOne`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.2.5/KagSizeNotOne) | error |  |
| [`ST2067-5:2020:5.2.5/KagSizeNotOne`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.2.5/KagSizeNotOne) | error |  |
| [`ST2067-5:2013:5.2.2/EssenceContainerLabelNotSingle`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.2.2/EssenceContainerLabelNotSingle) | error |  |
| [`ST2067-5:2020:5.2.2/EssenceContainerLabelNotSingle`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.2.2/EssenceContainerLabelNotSingle) | error |  |
| [`ST2067-5:2013:5.1.5/RandomIndexPackMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.5/RandomIndexPackMissing) | error |  |
| [`ST2067-5:2020:5.1.5/RandomIndexPackMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.5/RandomIndexPackMissing) | error |  |
| [`ST2067-5:2013:5.3/NotClosedComplete`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/NotClosedComplete) | error |  |
| [`ST2067-5:2020:5.3/NotClosedComplete`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/NotClosedComplete) | error |  |
| [`ST2067-5:2013:5.1.2/EssenceContainerNotGenericContainer`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.2/EssenceContainerNotGenericContainer) | error |  |
| [`ST2067-5:2020:5.1.2/EssenceContainerNotGenericContainer`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.2/EssenceContainerNotGenericContainer) | error |  |
| [`ST2067-5:2013:5.2.2/EssenceContainerLabelMismatch`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.2.2/EssenceContainerLabelMismatch) | error |  |
| [`ST2067-5:2020:5.2.2/EssenceContainerLabelMismatch`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.2.2/EssenceContainerLabelMismatch) | error |  |
| [`ST2067-5:2013:5.1.3/EssenceTrackNotSingle`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.3/EssenceTrackNotSingle) | error |  |
| [`ST2067-5:2020:5.1.3/EssenceTrackNotSingle`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.3/EssenceTrackNotSingle) | error |  |
| [`ST2067-5:2013:5.1.5/PartitionMixedContent`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.5/PartitionMixedContent) | error |  |
| [`ST2067-5:2020:5.1.5/PartitionMixedContent`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.5/PartitionMixedContent) | error |  |
| [`ST2067-5:2013:5.1.5/ClipWrappedPartitions`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.5/ClipWrappedPartitions) | error |  |
| [`ST2067-5:2020:5.1.5/ClipWrappedPartitions`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.5/ClipWrappedPartitions) | error |  |
| [`ST2067-5:2013:5.1.5/BodyPartitionsIrregular`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.5/BodyPartitionsIrregular) | error |  |
| [`ST2067-5:2020:5.1.5/BodyPartitionsIrregular`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.5/BodyPartitionsIrregular) | error |  |
| [`ST2067-5:2013:5.1.1/IndexTablesIncomplete`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.1/IndexTablesIncomplete) | error |  |
| [`ST2067-5:2020:5.1.1/IndexTablesIncomplete`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.1/IndexTablesIncomplete) | error |  |
| [`ST2067-5:2013:5.1.6/IndexTablesNotDistributed`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.6/IndexTablesNotDistributed) | error |  |
| [`ST2067-5:2020:5.1.6/IndexTablesNotDistributed`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.6/IndexTablesNotDistributed) | error |  |
| [`ST2067-5:2013:5.1.8/AudioIndexNotCalculated`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.8/AudioIndexNotCalculated) | error |  |
| [`ST2067-5:2020:5.1.8/AudioIndexNotCalculated`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.8/AudioIndexNotCalculated) | error |  |
| [`ST2067-5:2013:5.1.7/PictureNotFrameWrapped`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.7/PictureNotFrameWrapped) | error |  |
| [`ST2067-5:2020:5.1.7/PictureNotFrameWrapped`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.7/PictureNotFrameWrapped) | error |  |
| [`ST2067-5:2013:5.2.3/SystemItemPresent`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.2.3/SystemItemPresent) | warning |  |
| [`ST2067-5:2020:5.2.3/SystemItemPresent`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.2.3/SystemItemPresent) | warning |  |
| [`ST2067-5:2013:5.2.3/SystemItemTimecodeNotInFilePackage`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.2.3/SystemItemTimecodeNotInFilePackage) | warning |  |
| [`ST2067-5:2020:5.2.3/SystemItemTimecodeNotInFilePackage`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.2.3/SystemItemTimecodeNotInFilePackage) | warning |  |
| [`ST2067-5:2013:5.3/FooterNotClosedComplete`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/FooterNotClosedComplete) | error |  |
| [`ST2067-5:2020:5.3/FooterNotClosedComplete`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/FooterNotClosedComplete) | error |  |
| [`ST2067-5:2013:5.1.1/PrimaryPackageNotFilePackage`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.1/PrimaryPackageNotFilePackage) | error |  |
| [`ST2067-5:2020:5.1.1/PrimaryPackageNotFilePackage`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.1/PrimaryPackageNotFilePackage) | error |  |
| [`ST2067-5:2013:5.3/EssenceContainerDataStreamIds`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/EssenceContainerDataStreamIds) | error |  |
| [`ST2067-5:2020:5.3/EssenceContainerDataStreamIds`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/EssenceContainerDataStreamIds) | error |  |
| [`ST2067-5:2013:5.3/TrackEditRate`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/TrackEditRate) | error |  |
| [`ST2067-5:2020:5.3/TrackEditRate`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/TrackEditRate) | error |  |
| [`ST2067-5:2013:5.3/MultipleDescriptorNotAllowed`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/MultipleDescriptorNotAllowed) | error |  |
| [`ST2067-5:2020:5.3/MultipleDescriptorNotAllowed`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/MultipleDescriptorNotAllowed) | error |  |
| [`ST2067-5:2013:5.3/LocatorPresent`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/LocatorPresent) | warning |  |
| [`ST2067-5:2020:5.3/LocatorPresent`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/LocatorPresent) | warning |  |
| [`ST2067-5:2013:5.3/HeaderPartitionNotAtStart`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/HeaderPartitionNotAtStart) | error |  |
| [`ST2067-5:2020:5.3/HeaderPartitionNotAtStart`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/HeaderPartitionNotAtStart) | error |  |
| [`ST2067-5:2013:5.3/FooterPartitionMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/FooterPartitionMissing) | error |  |
| [`ST2067-5:2020:5.3/FooterPartitionMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/FooterPartitionMissing) | error |  |
| [`ST2067-5:2013:5.1.4/InterleavedEssenceContainers`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.4/InterleavedEssenceContainers) | error |  |
| [`ST2067-5:2020:5.1.4/InterleavedEssenceContainers`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.4/InterleavedEssenceContainers) | error |  |
| [`ST2067-5:2013:5.1.8/PcmAudioNotClipWrapped`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.8/PcmAudioNotClipWrapped) | error |  |
| [`ST2067-5:2020:5.1.8/PcmAudioNotClipWrapped`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.8/PcmAudioNotClipWrapped) | error |  |
| [`ST2067-5:2013:5.3/WaveDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/WaveDescriptorMissing) | error |  |
| [`ST2067-5:2020:5.3/WaveDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/WaveDescriptorMissing) | error |  |
| [`ST2067-5:2013:5.1.3/EssenceElementTypesMixed`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.3/EssenceElementTypesMixed) | error |  |
| [`ST2067-5:2020:5.1.3/EssenceElementTypesMixed`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.3/EssenceElementTypesMixed) | error |  |
| [`ST2067-5:2013:5.1.6/IndexPartitionNotAdjacent`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.6/IndexPartitionNotAdjacent) | error |  |
| [`ST2067-5:2020:5.1.6/IndexPartitionNotAdjacent`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.6/IndexPartitionNotAdjacent) | error |  |
| [`ST2067-5:2013:5.3/DurationNotAccurate`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/DurationNotAccurate) | error |  |
| [`ST2067-5:2020:5.3/DurationNotAccurate`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/DurationNotAccurate) | error |  |
| [`ST2067-5:2013:5.3/DurationUnknown`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/DurationUnknown) | error |  |
| [`ST2067-5:2020:5.3/DurationUnknown`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/DurationUnknown) | error |  |
| [`ST2067-5:2013:5.3/MpegDescriptorItemMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/MpegDescriptorItemMissing) | error |  |
| [`ST2067-5:2020:5.3/MpegDescriptorItemMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/MpegDescriptorItemMissing) | error |  |
| [`ST2067-5:2013:5.3/VbiDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/VbiDescriptorMissing) | error |  |
| [`ST2067-5:2020:5.3/VbiDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/VbiDescriptorMissing) | error |  |
| [`ST2067-5:2013:5.3/AncDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/AncDescriptorMissing) | error |  |
| [`ST2067-5:2020:5.3/AncDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/AncDescriptorMissing) | error |  |
| [`ST2067-5:2013:5.3.1/GenerationIdNotResolved`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3.1/GenerationIdNotResolved) | error |  |
| [`ST2067-5:2020:5.3.1/GenerationIdNotResolved`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3.1/GenerationIdNotResolved) | error |  |
| [`ST2067-5:2013:5.3/StaticTrackMetadata`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/StaticTrackMetadata) | warning |  |
| [`ST2067-5:2020:5.3/StaticTrackMetadata`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/StaticTrackMetadata) | warning |  |
| [`ST2067-5:2013:5.4.1/DescriptiveSchemeNotListed`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.4.1/DescriptiveSchemeNotListed) | error |  |
| [`ST2067-5:2020:5.4.1/DescriptiveSchemeNotListed`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.4.1/DescriptiveSchemeNotListed) | error |  |
| [`ST2067-5:2013:5.1.1/AudioEssenceNotClipWrapped`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.1/AudioEssenceNotClipWrapped) | error |  |
| [`ST2067-5:2020:5.1.1/AudioEssenceNotClipWrapped`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.1/AudioEssenceNotClipWrapped) | error |  |
| [`ST2067-5:2013:5.1.1/DataNotClipOrFrameWrapped`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.1/DataNotClipOrFrameWrapped) | error |  |
| [`ST2067-5:2020:5.1.1/DataNotClipOrFrameWrapped`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.1/DataNotClipOrFrameWrapped) | error |  |
| [`ST2067-5:2013:5.1.8/AudioIndexNotVariable`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.1.8/AudioIndexNotVariable) | error |  |
| [`ST2067-5:2020:5.1.8/AudioIndexNotVariable`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.1.8/AudioIndexNotVariable) | error |  |
| [`ST2067-5:2013:5.3.1/GenerationIdMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3.1/GenerationIdMissing) | warning |  |
| [`ST2067-5:2020:5.3.1/GenerationIdMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3.1/GenerationIdMissing) | warning |  |
| [`ST2067-5:2013:5.3/ContentStoragePackages`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/ContentStoragePackages) | error |  |
| [`ST2067-5:2020:5.3/ContentStoragePackages`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/ContentStoragePackages) | error |  |
| [`ST2067-5:2013:5.3/EssenceContainerDataNotSingle`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/EssenceContainerDataNotSingle) | error |  |
| [`ST2067-5:2020:5.3/EssenceContainerDataNotSingle`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/EssenceContainerDataNotSingle) | error |  |
| [`ST2067-5:2013:5.3/MaterialPackageSourceClipNotSingle`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/MaterialPackageSourceClipNotSingle) | error |  |
| [`ST2067-5:2020:5.3/MaterialPackageSourceClipNotSingle`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/MaterialPackageSourceClipNotSingle) | error |  |
| [`ST2067-5:2013:5.3/MaterialPackageDurationMismatch`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/MaterialPackageDurationMismatch) | error |  |
| [`ST2067-5:2020:5.3/MaterialPackageDurationMismatch`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/MaterialPackageDurationMismatch) | error |  |
| [`ST2067-5:2013:5.3/EssenceDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2013:5.3/EssenceDescriptorMissing) | error |  |
| [`ST2067-5:2020:5.3/EssenceDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-5#ST2067-5:2020:5.3/EssenceDescriptorMissing) | error |  |



## SMPTE ST 2067-9 — Sidecar Composition Map

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2067-9:2018:7.2.5/SignatureDigestMismatch`](/imferno/pr-329/reference/requirements/st2067-9#ST2067-9:2018:7.2.5/SignatureDigestMismatch) | error |  |
| [`ST2067-9:2018:7.2.5/SignatureValueInvalid`](/imferno/pr-329/reference/requirements/st2067-9#ST2067-9:2018:7.2.5/SignatureValueInvalid) | error |  |
| [`ST2067-9:2018:7.2.4/SignerNotSigningCertificate`](/imferno/pr-329/reference/requirements/st2067-9#ST2067-9:2018:7.2.4/SignerNotSigningCertificate) | error |  |
| [`ST2067-9:2018:7.2.4/SignerX509Data`](/imferno/pr-329/reference/requirements/st2067-9#ST2067-9:2018:7.2.4/SignerX509Data) | error |  |
| [`ST2067-9:2018:6.1/MalformedXml`](/imferno/pr-329/reference/requirements/st2067-9#ST2067-9:2018:6.1/MalformedXml) | critical |  |
| [`ST2067-9:2018:5/SidecarAssetReferencedByVirtualTrack`](/imferno/pr-329/reference/requirements/st2067-9#ST2067-9:2018:5/SidecarAssetReferencedByVirtualTrack) | error |  |
| [`ST2067-9:2018:7.2.3/DuplicateAssetId`](/imferno/pr-329/reference/requirements/st2067-9#ST2067-9:2018:7.2.3/DuplicateAssetId) | error |  |
| [`ST2067-9:2018:7.2.4/SignerWithoutSignature`](/imferno/pr-329/reference/requirements/st2067-9#ST2067-9:2018:7.2.4/SignerWithoutSignature) | error |  |
| [`ST2067-9:2018:7.2.5/SignatureWithoutSigner`](/imferno/pr-329/reference/requirements/st2067-9#ST2067-9:2018:7.2.5/SignatureWithoutSigner) | error |  |
| [`ST2067-9:2018:8/SidecarAssetNotFound`](/imferno/pr-329/reference/requirements/st2067-9#ST2067-9:2018:8/SidecarAssetNotFound) | error |  |
| [`ST2067-9:2018:7.3.1.1/CplNotFound`](/imferno/pr-329/reference/requirements/st2067-9#ST2067-9:2018:7.3.1.1/CplNotFound) | warning |  |
| [`ST2067-9:2018:7.3.1.1/DuplicateCplId`](/imferno/pr-329/reference/requirements/st2067-9#ST2067-9:2018:7.3.1.1/DuplicateCplId) | error |  |



## SMPTE ST 2067-20 — Application #2

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2067-20:2013:7.1/ApplicationIdentification`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:7.1/ApplicationIdentification) | error |  |
| [`ST2067-20:2016:7.1/ApplicationIdentification`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:7.1/ApplicationIdentification) | error |  |
| [`ST2067-20:2013:7.1/AppIdMismatch`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:7.1/AppIdMismatch) | warning |  |
| [`ST2067-20:2016:7.1/AppIdMismatch`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:7.1/AppIdMismatch) | warning |  |
| [`ST2067-20:2013:5.1.2/ImageCharacteristics`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:5.1.2/ImageCharacteristics) | error |  |
| [`ST2067-20:2016:5.1.2/ImageCharacteristics`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:5.1.2/ImageCharacteristics) | error |  |
| [`ST2067-20:2013:6.1.2.1.5/TransferCharacteristic`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.5/TransferCharacteristic) | error |  |
| [`ST2067-20:2016:6.1.2.1.5/TransferCharacteristic`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.5/TransferCharacteristic) | error |  |
| [`ST2067-20:2013:6.1.2.1.6/CodingEquations`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.6/CodingEquations) | error |  |
| [`ST2067-20:2016:6.1.2.1.6/CodingEquations`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.6/CodingEquations) | error |  |
| [`ST2067-20:2013:6.1.2.1.7/ColorPrimaries`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.7/ColorPrimaries) | error |  |
| [`ST2067-20:2016:6.1.2.1.7/ColorPrimaries`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.7/ColorPrimaries) | error |  |
| [`ST2067-20:2013:6.1.2/J2KRequired`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2/J2KRequired) | error |  |
| [`ST2067-20:2016:6.1.2/J2KRequired`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2/J2KRequired) | error |  |
| [`ST2067-20:2013:6.1.2.1.8/PictureEssenceCoding`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.8/PictureEssenceCoding) | error |  |
| [`ST2067-20:2016:6.1.2.1.8/PictureEssenceCoding`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.8/PictureEssenceCoding) | error |  |
| [`ST2067-20:2013:6.1.2.1.8/PictureEssenceCodingRsiz`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.8/PictureEssenceCodingRsiz) | error |  |
| [`ST2067-20:2016:6.1.2.1.8/PictureEssenceCodingRsiz`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.8/PictureEssenceCodingRsiz) | error |  |
| [`ST2067-20:2013:6.1.2.1.4/FrameLayout`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.4/FrameLayout) | error |  |
| [`ST2067-20:2016:6.1.2.1.4/FrameLayout`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.4/FrameLayout) | error |  |
| [`ST2067-20:2013:6.1.2.1.1/StoredF2Offset`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.1/StoredF2Offset) | error |  |
| [`ST2067-20:2016:6.1.2.1.1/StoredF2Offset`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.1/StoredF2Offset) | error |  |
| [`ST2067-20:2013:6.1.2.1.1/SampledWidth`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.1/SampledWidth) | error |  |
| [`ST2067-20:2016:6.1.2.1.1/SampledWidth`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.1/SampledWidth) | error |  |
| [`ST2067-20:2013:6.1.2.1.1/SampledHeight`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.1/SampledHeight) | error |  |
| [`ST2067-20:2016:6.1.2.1.1/SampledHeight`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.1/SampledHeight) | error |  |
| [`ST2067-20:2013:6.1.2.1.1/SampledXOffset`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.1/SampledXOffset) | error |  |
| [`ST2067-20:2016:6.1.2.1.1/SampledXOffset`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.1/SampledXOffset) | error |  |
| [`ST2067-20:2013:6.1.2.1.1/SampledYOffset`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.1/SampledYOffset) | error |  |
| [`ST2067-20:2016:6.1.2.1.1/SampledYOffset`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.1/SampledYOffset) | error |  |
| [`ST2067-20:2013:6.1.2.1.1/DisplayF2Offset`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.1/DisplayF2Offset) | error |  |
| [`ST2067-20:2016:6.1.2.1.1/DisplayF2Offset`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.1/DisplayF2Offset) | error |  |
| [`ST2067-20:2013:6.1.2.1.1/AlphaTransparency`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.1/AlphaTransparency) | error |  |
| [`ST2067-20:2016:6.1.2.1.1/AlphaTransparency`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.1/AlphaTransparency) | error |  |
| [`ST2067-20:2013:6.1.2.1.1/ImageAlignmentOffset`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.1/ImageAlignmentOffset) | error |  |
| [`ST2067-20:2016:6.1.2.1.1/ImageAlignmentOffset`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.1/ImageAlignmentOffset) | error |  |
| [`ST2067-20:2013:6.1.2.1.1/ImageStartOffset`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.1/ImageStartOffset) | error |  |
| [`ST2067-20:2016:6.1.2.1.1/ImageStartOffset`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.1/ImageStartOffset) | error |  |
| [`ST2067-20:2013:6.1.2.1.1/ImageEndOffset`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.1/ImageEndOffset) | error |  |
| [`ST2067-20:2016:6.1.2.1.1/ImageEndOffset`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.1/ImageEndOffset) | error |  |
| [`ST2067-20:2013:6.1.2.1.1/FieldDominance`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.1/FieldDominance) | error |  |
| [`ST2067-20:2016:6.1.2.1.1/FieldDominance`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.1/FieldDominance) | error |  |
| [`ST2067-20:2013:6.1.2.1.1/TransferCharacteristicMissing`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.1/TransferCharacteristicMissing) | error |  |
| [`ST2067-20:2016:6.1.2.1.1/TransferCharacteristicMissing`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.1/TransferCharacteristicMissing) | error |  |
| [`ST2067-20:2013:6.1.2.1.1/ColorPrimariesMissing`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.1/ColorPrimariesMissing) | error |  |
| [`ST2067-20:2016:6.1.2.1.1/ColorPrimariesMissing`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.1/ColorPrimariesMissing) | error |  |
| [`ST2067-20:2013:6.1.2.1.1/CodingEquationsMissing`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.1/CodingEquationsMissing) | error |  |
| [`ST2067-20:2016:6.1.2.1.1/CodingEquationsMissing`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.1/CodingEquationsMissing) | error |  |
| [`ST2067-20:2013:6.1.2.1.1/RequiredPictureCompression`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.1/RequiredPictureCompression) | error |  |
| [`ST2067-20:2016:6.1.2.1.1/RequiredPictureCompression`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.1/RequiredPictureCompression) | error |  |
| [`ST2067-20:2013:6.1.2.2.1/ComponentMaxRef`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.2.1/ComponentMaxRef) | error |  |
| [`ST2067-20:2016:6.1.2.2.1/ComponentMaxRef`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.2.1/ComponentMaxRef) | error |  |
| [`ST2067-20:2013:6.1.2.2.1/ComponentMinRef`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.2.1/ComponentMinRef) | error |  |
| [`ST2067-20:2016:6.1.2.2.1/ComponentMinRef`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.2.1/ComponentMinRef) | error |  |
| [`ST2067-20:2013:6.1.2.2.1/AlphaMaxRef`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.2.1/AlphaMaxRef) | error |  |
| [`ST2067-20:2016:6.1.2.2.1/AlphaMaxRef`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.2.1/AlphaMaxRef) | error |  |
| [`ST2067-20:2013:6.1.2.2.1/AlphaMinRef`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.2.1/AlphaMinRef) | error |  |
| [`ST2067-20:2016:6.1.2.2.1/AlphaMinRef`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.2.1/AlphaMinRef) | error |  |
| [`ST2067-20:2013:6.1.2.2.1/ScanningDirection`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.2.1/ScanningDirection) | error |  |
| [`ST2067-20:2016:6.1.2.2.1/ScanningDirection`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.2.1/ScanningDirection) | error |  |
| [`ST2067-20:2013:6.1.2.2.1/Palette`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.2.1/Palette) | error |  |
| [`ST2067-20:2016:6.1.2.2.1/Palette`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.2.1/Palette) | error |  |
| [`ST2067-20:2013:6.1.2.2.1/PaletteLayout`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.2.1/PaletteLayout) | error |  |
| [`ST2067-20:2016:6.1.2.2.1/PaletteLayout`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.2.1/PaletteLayout) | error |  |
| [`ST2067-20:2013:6.1.2.2.2/ComponentRefValues`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.2.2/ComponentRefValues) | error |  |
| [`ST2067-20:2016:6.1.2.2.2/ComponentRefValues`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.2.2/ComponentRefValues) | error |  |
| [`ST2067-20:2013:6.1.2.3.1/ComponentDepth`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.3.1/ComponentDepth) | error |  |
| [`ST2067-20:2016:6.1.2.3.1/ComponentDepth`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.3.1/ComponentDepth) | error |  |
| [`ST2067-20:2013:6.1.2.3.1/VerticalSubsampling`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.3.1/VerticalSubsampling) | error |  |
| [`ST2067-20:2016:6.1.2.3.1/VerticalSubsampling`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.3.1/VerticalSubsampling) | error |  |
| [`ST2067-20:2013:6.1.2.3.1/ColorSiting`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.3.1/ColorSiting) | error |  |
| [`ST2067-20:2016:6.1.2.3.1/ColorSiting`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.3.1/ColorSiting) | error |  |
| [`ST2067-20:2013:6.1.2.3.1/ReversedByteOrder`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.3.1/ReversedByteOrder) | error |  |
| [`ST2067-20:2016:6.1.2.3.1/ReversedByteOrder`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.3.1/ReversedByteOrder) | error |  |
| [`ST2067-20:2013:6.1.2.3.1/PaddingBits`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.3.1/PaddingBits) | error |  |
| [`ST2067-20:2016:6.1.2.3.1/PaddingBits`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.3.1/PaddingBits) | error |  |
| [`ST2067-20:2013:6.1.2.3.1/AlphaSampleDepth`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.3.1/AlphaSampleDepth) | error |  |
| [`ST2067-20:2016:6.1.2.3.1/AlphaSampleDepth`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.3.1/AlphaSampleDepth) | error |  |
| [`ST2067-20:2013:6.1.2.3.1/RefLevelMissing`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.3.1/RefLevelMissing) | error |  |
| [`ST2067-20:2016:6.1.2.3.1/RefLevelMissing`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.3.1/RefLevelMissing) | error |  |
| [`ST2067-20:2013:6.1.2.3.2/HorizontalSubsampling`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.3.2/HorizontalSubsampling) | error |  |
| [`ST2067-20:2016:6.1.2.3.2/HorizontalSubsampling`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.3.2/HorizontalSubsampling) | error |  |
| [`ST2067-20:2013:6.1.2.3.3/BlackRefLevel`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.3.3/BlackRefLevel) | error |  |
| [`ST2067-20:2016:6.1.2.3.3/BlackRefLevel`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.3.3/BlackRefLevel) | error |  |
| [`ST2067-20:2013:6.1.2.3.3/WhiteRefLevel`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.3.3/WhiteRefLevel) | error |  |
| [`ST2067-20:2016:6.1.2.3.3/WhiteRefLevel`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.3.3/WhiteRefLevel) | error |  |
| [`ST2067-20:2013:6.1.2.3.3/ColorRange`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.3.3/ColorRange) | error |  |
| [`ST2067-20:2016:6.1.2.3.3/ColorRange`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.3.3/ColorRange) | error |  |
| [`ST2067-20:2013:6.1.2.4.1/Jpeg2000SubDescriptor`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.4.1/Jpeg2000SubDescriptor) | warning |  |
| [`ST2067-20:2016:6.1.2.4.1/Jpeg2000SubDescriptor`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.4.1/Jpeg2000SubDescriptor) | warning |  |
| [`ST2067-20:2013:6.1.2.4.1/CodingStyle`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.4.1/CodingStyle) | error |  |
| [`ST2067-20:2016:6.1.2.4.1/CodingStyle`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.4.1/CodingStyle) | error |  |
| [`ST2067-20:2013:6.1.2.4.1/J2CLayout`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.4.1/J2CLayout) | error |  |
| [`ST2067-20:2016:6.1.2.4.1/J2CLayout`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.4.1/J2CLayout) | error |  |
| [`ST2067-20:2016:6.1.2.4.2/J2CLayoutValue`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.4.2/J2CLayoutValue) | error |  |
| [`ST2067-20:2013:7.2.1/HomogeneousImageEssence`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:7.2.1/HomogeneousImageEssence) | error |  |
| [`ST2067-20:2016:7.2.1/HomogeneousImageEssence`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:7.2.1/HomogeneousImageEssence) | error |  |
| [`ST2067-20:2013:7.4/SegmentDurationMultiple`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:7.4/SegmentDurationMultiple) | error |  |
| [`ST2067-20:2016:7.4/SegmentDurationMultiple`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:7.4/SegmentDurationMultiple) | error |  |
| [`ST2067-20:2013:6.1.2.1.2/StoredSize`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.1.2/StoredSize) | error |  |
| [`ST2067-20:2016:6.1.2.1.2/StoredSize`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.1.2/StoredSize) | error |  |
| [`ST2067-20:2013:5.1.4.1/FrameNotOneCodestream`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:5.1.4.1/FrameNotOneCodestream) | error |  |
| [`ST2067-20:2016:5.1.4.1/FrameNotOneCodestream`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:5.1.4.1/FrameNotOneCodestream) | error |  |
| [`ST2067-20:2013:6.1.2/CodestreamSubDescriptorMismatch`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2/CodestreamSubDescriptorMismatch) | error |  |
| [`ST2067-20:2016:6.1.2/CodestreamSubDescriptorMismatch`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2/CodestreamSubDescriptorMismatch) | error |  |
| [`ST2067-20:2013:6.1.2.3.1/ComponentDepthValue`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.3.1/ComponentDepthValue) | error |  |
| [`ST2067-20:2016:6.1.2.3.1/ComponentDepthValue`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.3.1/ComponentDepthValue) | error |  |
| [`ST2067-20:2013:6.1.2/WrappingNotP1`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2/WrappingNotP1) | error |  |
| [`ST2067-20:2016:6.1.2/WrappingNotP1`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2/WrappingNotP1) | error |  |
| [`ST2067-20:2013:6.1.2/WrappingNotI1`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2/WrappingNotI1) | error |  |
| [`ST2067-20:2016:6.1.2/WrappingNotI1`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2/WrappingNotI1) | error |  |
| [`ST2067-20:2013:6.1.2/PictureElementNumber`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2/PictureElementNumber) | error |  |
| [`ST2067-20:2016:6.1.2/PictureElementNumber`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2/PictureElementNumber) | error |  |
| [`ST2067-20:2013:6.1.2/DescriptorNotCdciOrRgba`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2/DescriptorNotCdciOrRgba) | error |  |
| [`ST2067-20:2016:6.1.2/DescriptorNotCdciOrRgba`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2/DescriptorNotCdciOrRgba) | error |  |
| [`ST2067-20:2013:6.1.2.4.1/Jpeg2000SubDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2.4.1/Jpeg2000SubDescriptorMissing) | error |  |
| [`ST2067-20:2016:6.1.2.4.1/Jpeg2000SubDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2.4.1/Jpeg2000SubDescriptorMissing) | error |  |
| [`ST2067-20:2013:5.1.3.3/InterlacedLinesOdd`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:5.1.3.3/InterlacedLinesOdd) | error |  |
| [`ST2067-20:2016:5.1.3.3/InterlacedLinesOdd`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:5.1.3.3/InterlacedLinesOdd) | error |  |
| [`ST2067-20:2013:5.1.3.9/Sampling444`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:5.1.3.9/Sampling444) | error |  |
| [`ST2067-20:2016:5.1.3.9/Sampling444`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:5.1.3.9/Sampling444) | error |  |
| [`ST2067-20:2013:5.1.3.9/Sampling422`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:5.1.3.9/Sampling422) | error |  |
| [`ST2067-20:2016:5.1.3.9/Sampling422`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:5.1.3.9/Sampling422) | error |  |
| [`ST2067-20:2013:5.1.4.2/ComponentOrder`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:5.1.4.2/ComponentOrder) | error |  |
| [`ST2067-20:2016:5.1.4.2/ComponentOrder`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:5.1.4.2/ComponentOrder) | error |  |
| [`ST2067-20:2013:6.1.2/RgbaDescriptorSubsampled`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2013:6.1.2/RgbaDescriptorSubsampled) | error |  |
| [`ST2067-20:2016:6.1.2/RgbaDescriptorSubsampled`](/imferno/pr-329/reference/requirements/st2067-20#ST2067-20:2016:6.1.2/RgbaDescriptorSubsampled) | error |  |



## SMPTE ST 2067-21 — Application #2E

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2067-21:2014:6.1/ColorSystem`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2014:6.1/ColorSystem) | error |  |
| [`ST2067-21:2016:6.1/ColorSystem`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:6.1/ColorSystem) | error |  |
| [`ST2067-21:2020:6.2/ColorSystem`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2/ColorSystem) | error |  |
| [`ST2067-21:2023:6.2/ColorSystem`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2/ColorSystem) | error |  |
| [`ST2067-21:2026:7.2/ColorSystem`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2/ColorSystem) | error |  |
| [`ST2067-21:2014:6.1.4/BlackRefLevel`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2014:6.1.4/BlackRefLevel) | error |  |
| [`ST2067-21:2016:6.3/BlackRefLevel`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:6.3/BlackRefLevel) | error |  |
| [`ST2067-21:2020:6.4.3/BlackRefLevel`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.4.3/BlackRefLevel) | error |  |
| [`ST2067-21:2023:6.4.3/BlackRefLevel`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.4.3/BlackRefLevel) | error |  |
| [`ST2067-21:2026:7.4.3/BlackRefLevel`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.4.3/BlackRefLevel) | error |  |
| [`ST2067-21:2014:6.1.4/WhiteRefLevel`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2014:6.1.4/WhiteRefLevel) | error |  |
| [`ST2067-21:2016:6.3/WhiteRefLevel`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:6.3/WhiteRefLevel) | error |  |
| [`ST2067-21:2020:6.4.3/WhiteRefLevel`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.4.3/WhiteRefLevel) | error |  |
| [`ST2067-21:2023:6.4.3/WhiteRefLevel`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.4.3/WhiteRefLevel) | error |  |
| [`ST2067-21:2026:7.4.3/WhiteRefLevel`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.4.3/WhiteRefLevel) | error |  |
| [`ST2067-21:2014:6.1.4/ColorRange`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2014:6.1.4/ColorRange) | error |  |
| [`ST2067-21:2016:6.3/ColorRange`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:6.3/ColorRange) | error |  |
| [`ST2067-21:2020:6.4.3/ColorRange`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.4.3/ColorRange) | error |  |
| [`ST2067-21:2023:6.4.3/ColorRange`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.4.3/ColorRange) | error |  |
| [`ST2067-21:2026:7.4.3/ColorRange`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.4.3/ColorRange) | error |  |
| [`ST2067-21:2014:7/ApplicationIdentification`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2014:7/ApplicationIdentification) | error |  |
| [`ST2067-21:2016:7.1/ApplicationIdentification`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:7.1/ApplicationIdentification) | error |  |
| [`ST2067-21:2020:7.1/ApplicationIdentification`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:7.1/ApplicationIdentification) | error |  |
| [`ST2067-21:2023:7.1/ApplicationIdentification`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:7.1/ApplicationIdentification) | error |  |
| [`ST2067-21:2026:8.1/ApplicationIdentification`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:8.1/ApplicationIdentification) | error |  |
| [`ST2067-21:2014:7/AppIdMismatch`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2014:7/AppIdMismatch) | warning |  |
| [`ST2067-21:2016:7.1/AppIdMismatch`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:7.1/AppIdMismatch) | warning |  |
| [`ST2067-21:2020:7.1/AppIdMismatch`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:7.1/AppIdMismatch) | warning |  |
| [`ST2067-21:2023:7.1/AppIdMismatch`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:7.1/AppIdMismatch) | warning |  |
| [`ST2067-21:2026:8.1/AppIdMismatch`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:8.1/AppIdMismatch) | warning |  |
| [`ST2067-21:2016:6.2/ComponentRefValues`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:6.2/ComponentRefValues) | error |  |
| [`ST2067-21:2020:6.3.2/ComponentRefValues`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.3.2/ComponentRefValues) | error |  |
| [`ST2067-21:2023:6.3.2/ComponentRefValues`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.3.2/ComponentRefValues) | error |  |
| [`ST2067-21:2026:7.3.2/ComponentRefValues`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.3.2/ComponentRefValues) | error |  |
| [`ST2067-21:2016:7.2/MaxCLLMaxFALL`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:7.2/MaxCLLMaxFALL) | info |  |
| [`ST2067-21:2020:7.5/MaxCLLMaxFALL`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:7.5/MaxCLLMaxFALL) | info |  |
| [`ST2067-21:2023:7.5/MaxCLLMaxFALL`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:7.5/MaxCLLMaxFALL) | info |  |
| [`ST2067-21:2026:8.3.3/MaxCLLMaxFALL`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:8.3.3/MaxCLLMaxFALL) | info |  |
| [`ST2067-21:2016:7.2/MaxCLLMaxFALLRepeated`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:7.2/MaxCLLMaxFALLRepeated) | error |  |
| [`ST2067-21:2020:7.5/MaxCLLMaxFALLRepeated`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:7.5/MaxCLLMaxFALLRepeated) | error |  |
| [`ST2067-21:2023:7.5/MaxCLLMaxFALLRepeated`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:7.5/MaxCLLMaxFALLRepeated) | error |  |
| [`ST2067-21:2026:8.3.3/MaxCLLMaxFALLRepeated`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:8.3.3/MaxCLLMaxFALLRepeated) | error |  |
| [`ST2067-21:2020:5.2/FrameRate`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.2/FrameRate) | error |  |
| [`ST2067-21:2023:5.2/FrameRate`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.2/FrameRate) | error |  |
| [`ST2067-21:2026:6.2.1/FrameRate`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.2.1/FrameRate) | error |  |
| [`ST2067-21:2020:5.2/Resolution`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.2/Resolution) | error |  |
| [`ST2067-21:2023:5.2/Resolution`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.2/Resolution) | error |  |
| [`ST2067-21:2026:6.2.1/Resolution`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.2.1/Resolution) | error |  |
| [`ST2067-21:2020:6.1.1/RequiredStoredWidth`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.1.1/RequiredStoredWidth) | error |  |
| [`ST2067-21:2023:6.1.1/RequiredStoredWidth`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.1.1/RequiredStoredWidth) | error |  |
| [`ST2067-21:2026:7.1.2/RequiredStoredWidth`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.1.2/RequiredStoredWidth) | error |  |
| [`ST2067-21:2020:6.1.1/RequiredStoredHeight`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.1.1/RequiredStoredHeight) | error |  |
| [`ST2067-21:2023:6.1.1/RequiredStoredHeight`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.1.1/RequiredStoredHeight) | error |  |
| [`ST2067-21:2026:7.1.2/RequiredStoredHeight`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.1.2/RequiredStoredHeight) | error |  |
| [`ST2067-21:2020:6.1.1/RequiredSampleRate`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.1.1/RequiredSampleRate) | error |  |
| [`ST2067-21:2023:6.1.1/RequiredSampleRate`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.1.1/RequiredSampleRate) | error |  |
| [`ST2067-21:2026:7.1.2/RequiredSampleRate`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.1.2/RequiredSampleRate) | error |  |
| [`ST2067-21:2020:6.1.1/RequiredFrameLayout`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.1.1/RequiredFrameLayout) | error |  |
| [`ST2067-21:2023:6.1.1/RequiredFrameLayout`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.1.1/RequiredFrameLayout) | error |  |
| [`ST2067-21:2026:7.1.2/RequiredFrameLayout`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.1.2/RequiredFrameLayout) | error |  |
| [`ST2067-21:2020:6.2.1/RequiredColorPrimaries`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/RequiredColorPrimaries) | error |  |
| [`ST2067-21:2023:6.2.1/RequiredColorPrimaries`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/RequiredColorPrimaries) | error |  |
| [`ST2067-21:2026:7.2.1.1/RequiredColorPrimaries`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/RequiredColorPrimaries) | error |  |
| [`ST2067-21:2020:6.2.1/RequiredTransferCharacteristic`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/RequiredTransferCharacteristic) | error |  |
| [`ST2067-21:2023:6.2.1/RequiredTransferCharacteristic`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/RequiredTransferCharacteristic) | error |  |
| [`ST2067-21:2026:7.2.1.1/RequiredTransferCharacteristic`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/RequiredTransferCharacteristic) | error |  |
| [`ST2067-21:2020:6.2.1/RequiredPictureCompression`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/RequiredPictureCompression) | error |  |
| [`ST2067-21:2023:6.2.1/RequiredPictureCompression`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/RequiredPictureCompression) | error |  |
| [`ST2067-21:2026:7.2.1.1/RequiredPictureCompression`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/RequiredPictureCompression) | error |  |
| [`ST2067-21:2020:6.4.1/RequiredComponentDepth`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.4.1/RequiredComponentDepth) | error |  |
| [`ST2067-21:2023:6.4.1/RequiredComponentDepth`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.4.1/RequiredComponentDepth) | error |  |
| [`ST2067-21:2026:7.4.1/RequiredComponentDepth`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.4.1/RequiredComponentDepth) | error |  |
| [`ST2067-21:2020:6.2.1/AlphaTransparency`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/AlphaTransparency) | error |  |
| [`ST2067-21:2023:6.2.1/AlphaTransparency`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/AlphaTransparency) | error |  |
| [`ST2067-21:2020:6.2.1/CodingEquationsMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/CodingEquationsMissing) | error |  |
| [`ST2067-21:2023:6.2.1/CodingEquationsMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/CodingEquationsMissing) | error |  |
| [`ST2067-21:2026:7.2.1.1/CodingEquationsMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/CodingEquationsMissing) | error |  |
| [`ST2067-21:2020:6.2.1/ColorPrimariesMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/ColorPrimariesMissing) | error |  |
| [`ST2067-21:2023:6.2.1/ColorPrimariesMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/ColorPrimariesMissing) | error |  |
| [`ST2067-21:2026:7.2.1.1/ColorPrimariesMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/ColorPrimariesMissing) | error |  |
| [`ST2067-21:2020:6.2.1/FieldDominance`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/FieldDominance) | error |  |
| [`ST2067-21:2023:6.2.1/FieldDominance`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/FieldDominance) | error |  |
| [`ST2067-21:2026:7.2.1.1/FieldDominance`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/FieldDominance) | error |  |
| [`ST2067-21:2020:6.2.1.3/FrameLayout`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1.3/FrameLayout) | error |  |
| [`ST2067-21:2023:6.2.1.3/FrameLayout`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1.3/FrameLayout) | error |  |
| [`ST2067-21:2026:7.2.1.4/FrameLayout`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.4/FrameLayout) | error |  |
| [`ST2067-21:2020:5.2/FrameLayoutInterlaced`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.2/FrameLayoutInterlaced) | error |  |
| [`ST2067-21:2023:5.2/FrameLayoutInterlaced`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.2/FrameLayoutInterlaced) | error |  |
| [`ST2067-21:2026:6.2.1/FrameLayoutInterlaced`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.2.1/FrameLayoutInterlaced) | error |  |
| [`ST2067-21:2020:5.2/StereoscopicInterlaced`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.2/StereoscopicInterlaced) | error |  |
| [`ST2067-21:2023:5.2/StereoscopicInterlaced`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.2/StereoscopicInterlaced) | error |  |
| [`ST2067-21:2026:6.2.1/StereoscopicInterlaced`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.2.1/StereoscopicInterlaced) | error |  |
| [`ST2067-21:2020:6.2.1/ImageAlignmentOffset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/ImageAlignmentOffset) | error |  |
| [`ST2067-21:2023:6.2.1/ImageAlignmentOffset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/ImageAlignmentOffset) | error |  |
| [`ST2067-21:2026:7.2.1.1/ImageAlignmentOffset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/ImageAlignmentOffset) | error |  |
| [`ST2067-21:2020:6.2.1/ImageEndOffset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/ImageEndOffset) | error |  |
| [`ST2067-21:2023:6.2.1/ImageEndOffset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/ImageEndOffset) | error |  |
| [`ST2067-21:2026:7.2.1.1/ImageEndOffset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/ImageEndOffset) | error |  |
| [`ST2067-21:2020:6.2.1/ImageStartOffset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/ImageStartOffset) | error |  |
| [`ST2067-21:2023:6.2.1/ImageStartOffset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/ImageStartOffset) | error |  |
| [`ST2067-21:2026:7.2.1.1/ImageStartOffset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/ImageStartOffset) | error |  |
| [`ST2067-21:2020:6.2.1/SampledHeight`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/SampledHeight) | error |  |
| [`ST2067-21:2023:6.2.1/SampledHeight`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/SampledHeight) | error |  |
| [`ST2067-21:2026:7.2.1.1/SampledHeight`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/SampledHeight) | error |  |
| [`ST2067-21:2020:6.2.1/SampledWidth`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/SampledWidth) | error |  |
| [`ST2067-21:2023:6.2.1/SampledWidth`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/SampledWidth) | error |  |
| [`ST2067-21:2026:7.2.1.1/SampledWidth`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/SampledWidth) | error |  |
| [`ST2067-21:2020:6.2.1/SampledXOffset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/SampledXOffset) | error |  |
| [`ST2067-21:2023:6.2.1/SampledXOffset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/SampledXOffset) | error |  |
| [`ST2067-21:2026:7.2.1.1/SampledXOffset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/SampledXOffset) | error |  |
| [`ST2067-21:2020:6.2.1/SampledYOffset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/SampledYOffset) | error |  |
| [`ST2067-21:2023:6.2.1/SampledYOffset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/SampledYOffset) | error |  |
| [`ST2067-21:2026:7.2.1.1/SampledYOffset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/SampledYOffset) | error |  |
| [`ST2067-21:2020:6.2.1/StoredF2Offset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/StoredF2Offset) | error |  |
| [`ST2067-21:2023:6.2.1/StoredF2Offset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/StoredF2Offset) | error |  |
| [`ST2067-21:2026:7.2.1.1/StoredF2Offset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/StoredF2Offset) | error |  |
| [`ST2067-21:2020:6.2.1/TransferCharacteristicMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/TransferCharacteristicMissing) | error |  |
| [`ST2067-21:2023:6.2.1/TransferCharacteristicMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/TransferCharacteristicMissing) | error |  |
| [`ST2067-21:2026:7.2.1.1/TransferCharacteristicMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/TransferCharacteristicMissing) | error |  |
| [`ST2067-21:2020:6.2.2/TransferCharacteristicUnknown`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.2/TransferCharacteristicUnknown) | error |  |
| [`ST2067-21:2023:6.2.2/TransferCharacteristicUnknown`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.2/TransferCharacteristicUnknown) | error |  |
| [`ST2067-21:2026:7.2.2/TransferCharacteristicUnknown`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.2/TransferCharacteristicUnknown) | error |  |
| [`ST2067-21:2020:6.2.3/CodingEquationsUnknown`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.3/CodingEquationsUnknown) | error |  |
| [`ST2067-21:2023:6.2.3/CodingEquationsUnknown`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.3/CodingEquationsUnknown) | error |  |
| [`ST2067-21:2026:7.2.3/CodingEquationsUnknown`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.3/CodingEquationsUnknown) | error |  |
| [`ST2067-21:2020:6.2.4/ColorPrimariesUnknown`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.4/ColorPrimariesUnknown) | error |  |
| [`ST2067-21:2023:6.2.4/ColorPrimariesUnknown`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.4/ColorPrimariesUnknown) | error |  |
| [`ST2067-21:2026:7.2.4/ColorPrimariesUnknown`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.4/ColorPrimariesUnknown) | error |  |
| [`ST2067-21:2020:6.2.5/J2KRequired`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.5/J2KRequired) | error |  |
| [`ST2067-21:2023:6.2.5/J2KRequired`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.5/J2KRequired) | error |  |
| [`ST2067-21:2026:7.2.5/J2KRequired`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.5/J2KRequired) | error |  |
| [`ST2067-21:2020:6.3.1/AlphaMaxRef`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.3.1/AlphaMaxRef) | error |  |
| [`ST2067-21:2023:6.3.1/AlphaMaxRef`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.3.1/AlphaMaxRef) | error |  |
| [`ST2067-21:2026:7.3.1/AlphaMaxRef`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.3.1/AlphaMaxRef) | error |  |
| [`ST2067-21:2020:6.3.1/AlphaMinRef`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.3.1/AlphaMinRef) | error |  |
| [`ST2067-21:2023:6.3.1/AlphaMinRef`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.3.1/AlphaMinRef) | error |  |
| [`ST2067-21:2026:7.3.1/AlphaMinRef`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.3.1/AlphaMinRef) | error |  |
| [`ST2067-21:2020:6.3.1/ComponentMaxRef`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.3.1/ComponentMaxRef) | error |  |
| [`ST2067-21:2023:6.3.1/ComponentMaxRef`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.3.1/ComponentMaxRef) | error |  |
| [`ST2067-21:2026:7.3.1/ComponentMaxRef`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.3.1/ComponentMaxRef) | error |  |
| [`ST2067-21:2020:6.3.1/ComponentMinRef`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.3.1/ComponentMinRef) | error |  |
| [`ST2067-21:2023:6.3.1/ComponentMinRef`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.3.1/ComponentMinRef) | error |  |
| [`ST2067-21:2026:7.3.1/ComponentMinRef`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.3.1/ComponentMinRef) | error |  |
| [`ST2067-21:2020:6.3.1/Palette`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.3.1/Palette) | error |  |
| [`ST2067-21:2023:6.3.1/Palette`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.3.1/Palette) | error |  |
| [`ST2067-21:2026:7.3.1/Palette`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.3.1/Palette) | error |  |
| [`ST2067-21:2020:6.3.1/PaletteLayout`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.3.1/PaletteLayout) | error |  |
| [`ST2067-21:2023:6.3.1/PaletteLayout`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.3.1/PaletteLayout) | error |  |
| [`ST2067-21:2026:7.3.1/PaletteLayout`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.3.1/PaletteLayout) | error |  |
| [`ST2067-21:2020:6.3.1/ScanningDirection`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.3.1/ScanningDirection) | error |  |
| [`ST2067-21:2023:6.3.1/ScanningDirection`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.3.1/ScanningDirection) | error |  |
| [`ST2067-21:2026:7.3.1/ScanningDirection`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.3.1/ScanningDirection) | error |  |
| [`ST2067-21:2020:6.4.1/AlphaSampleDepth`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.4.1/AlphaSampleDepth) | error |  |
| [`ST2067-21:2023:6.4.1/AlphaSampleDepth`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.4.1/AlphaSampleDepth) | error |  |
| [`ST2067-21:2026:7.4.1/AlphaSampleDepth`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.4.1/AlphaSampleDepth) | error |  |
| [`ST2067-21:2020:6.4.1/ColorSiting`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.4.1/ColorSiting) | error |  |
| [`ST2067-21:2023:6.4.1/ColorSiting`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.4.1/ColorSiting) | error |  |
| [`ST2067-21:2026:7.4.1/ColorSiting`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.4.1/ColorSiting) | error |  |
| [`ST2067-21:2020:6.4.1/ComponentDepth`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.4.1/ComponentDepth) | error |  |
| [`ST2067-21:2023:6.4.1/ComponentDepth`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.4.1/ComponentDepth) | error |  |
| [`ST2067-21:2026:7.4.1/ComponentDepth`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.4.1/ComponentDepth) | error |  |
| [`ST2067-21:2020:6.4.2/HorizontalSubsampling`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.4.2/HorizontalSubsampling) | error |  |
| [`ST2067-21:2023:6.4.2/HorizontalSubsampling`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.4.2/HorizontalSubsampling) | error |  |
| [`ST2067-21:2026:7.4.2/HorizontalSubsampling`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.4.2/HorizontalSubsampling) | error |  |
| [`ST2067-21:2020:6.4.1/PaddingBits`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.4.1/PaddingBits) | error |  |
| [`ST2067-21:2023:6.4.1/PaddingBits`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.4.1/PaddingBits) | error |  |
| [`ST2067-21:2026:7.4.1/PaddingBits`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.4.1/PaddingBits) | error |  |
| [`ST2067-21:2020:6.4.1/ReversedByteOrder`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.4.1/ReversedByteOrder) | error |  |
| [`ST2067-21:2023:6.4.1/ReversedByteOrder`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.4.1/ReversedByteOrder) | error |  |
| [`ST2067-21:2026:7.4.1/ReversedByteOrder`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.4.1/ReversedByteOrder) | error |  |
| [`ST2067-21:2020:6.4.1/VerticalSubsampling`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.4.1/VerticalSubsampling) | error |  |
| [`ST2067-21:2023:6.4.1/VerticalSubsampling`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.4.1/VerticalSubsampling) | error |  |
| [`ST2067-21:2026:7.4.1/VerticalSubsampling`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.4.1/VerticalSubsampling) | error |  |
| [`ST2067-21:2020:6.5.1/CodingStyle`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.5.1/CodingStyle) | error |  |
| [`ST2067-21:2023:6.5.1/CodingStyle`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.5.1/CodingStyle) | error |  |
| [`ST2067-21:2026:7.5.1/CodingStyle`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.5.1/CodingStyle) | error |  |
| [`ST2067-21:2020:6.5.1/J2CLayout`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.5.1/J2CLayout) | error |  |
| [`ST2067-21:2023:6.5.1/J2CLayout`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.5.1/J2CLayout) | error |  |
| [`ST2067-21:2026:7.5.1/J2CLayout`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.5.1/J2CLayout) | error |  |
| [`ST2067-21:2020:6.5.1/Jpeg2000SubDescriptor`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.5.1/Jpeg2000SubDescriptor) | warning |  |
| [`ST2067-21:2023:6.5.1/Jpeg2000SubDescriptor`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.5.1/Jpeg2000SubDescriptor) | warning |  |
| [`ST2067-21:2026:7.5.1/Jpeg2000SubDescriptor`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.5.1/Jpeg2000SubDescriptor) | warning |  |
| [`ST2067-21:2020:5.5.2/J2KHtNotAllowed`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.5.2/J2KHtNotAllowed) | warning |  |
| [`ST2067-21:2020:5.5.2/J2K4KResolution`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.5.2/J2K4KResolution) | warning |  |
| [`ST2067-21:2023:5.5.2/J2K4KResolution`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.5.2/J2K4KResolution) | warning |  |
| [`ST2067-21:2026:6.5.2/J2K4KResolution`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.5.2/J2K4KResolution) | warning |  |
| [`ST2067-21:2020:5.5.2/J2K2KResolution`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.5.2/J2K2KResolution) | warning |  |
| [`ST2067-21:2023:5.5.2/J2K2KResolution`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.5.2/J2K2KResolution) | warning |  |
| [`ST2067-21:2026:6.5.2/J2K2KResolution`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.5.2/J2K2KResolution) | warning |  |
| [`ST2067-21:2020:5.5.2/J2KBcpResolution`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.5.2/J2KBcpResolution) | warning |  |
| [`ST2067-21:2023:5.5.2/J2KBcpResolution`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.5.2/J2KBcpResolution) | warning |  |
| [`ST2067-21:2026:6.5.2/J2KBcpResolution`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.5.2/J2KBcpResolution) | warning |  |
| [`ST2067-21:2020:5.5.2/J2KProfileNotAllowed`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.5.2/J2KProfileNotAllowed) | warning |  |
| [`ST2067-21:2023:5.5.2/J2KProfileNotAllowed`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.5.2/J2KProfileNotAllowed) | warning |  |
| [`ST2067-21:2026:6.5.2/J2KProfileNotAllowed`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.5.2/J2KProfileNotAllowed) | warning |  |
| [`ST2067-21:2020:7.2/HomogeneousImageEssence`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:7.2/HomogeneousImageEssence) | error |  |
| [`ST2067-21:2023:7.2/HomogeneousImageEssence`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:7.2/HomogeneousImageEssence) | error |  |
| [`ST2067-21:2026:8.2/HomogeneousImageEssence`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:8.2/HomogeneousImageEssence) | error |  |
| [`ST2067-21:2020:7.4/SegmentDurationMultiple`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:7.4/SegmentDurationMultiple) | error |  |
| [`ST2067-21:2023:7.4/SegmentDurationMultiple`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:7.4/SegmentDurationMultiple) | error |  |
| [`ST2067-21:2026:8.3.2/SegmentDurationMultiple`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:8.3.2/SegmentDurationMultiple) | error |  |
| [`ST2067-21:2023:6.5.1/J2KExtendedCapabilities`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.5.1/J2KExtendedCapabilities) | error |  |
| [`ST2067-21:2026:7.5.1/J2KExtendedCapabilities`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.5.1/J2KExtendedCapabilities) | error |  |
| [`ST2067-21:2026:H/HtIrvParameterBMax`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:H/HtIrvParameterBMax) | error |  |
| [`ST2067-21:2026:H/HtIrvParameterBRecommended`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:H/HtIrvParameterBRecommended) | warning |  |
| [`ST2067-21:2026:6.5.2/J2K8KResolution`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.5.2/J2K8KResolution) | warning |  |
| [`ST2067-21:2020:6.4.1/RefLevelMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.4.1/RefLevelMissing) | error |  |
| [`ST2067-21:2023:6.4.1/RefLevelMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.4.1/RefLevelMissing) | error |  |
| [`ST2067-21:2026:7.4.1/RefLevelMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.4.1/RefLevelMissing) | error |  |
| [`ST2067-21:2020:6.2.1/DisplayF2Offset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1/DisplayF2Offset) | error |  |
| [`ST2067-21:2023:6.2.1/DisplayF2Offset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/DisplayF2Offset) | error |  |
| [`ST2067-21:2026:7.2.1.1/DisplayF2Offset`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/DisplayF2Offset) | error |  |
| [`ST2067-21:2020:6.5.2/J2CLayoutValue`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.5.2/J2CLayoutValue) | error |  |
| [`ST2067-21:2023:6.5.2/J2CLayoutValue`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.5.2/J2CLayoutValue) | error |  |
| [`ST2067-21:2026:7.5.2/J2CLayoutValue`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.5.2/J2CLayoutValue) | error |  |
| [`ST2067-21:2016:6.1.4/PictureEssenceCoding`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:6.1.4/PictureEssenceCoding) | error |  |
| [`ST2067-21:2020:6.2.5/PictureEssenceCoding`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.5/PictureEssenceCoding) | error |  |
| [`ST2067-21:2023:6.2.5/PictureEssenceCoding`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.5/PictureEssenceCoding) | error |  |
| [`ST2067-21:2026:7.2.5/PictureEssenceCoding`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.5/PictureEssenceCoding) | error |  |
| [`ST2067-21:2023:I/HtCodestreamConstraints`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:I/HtCodestreamConstraints) | error |  |
| [`ST2067-21:2026:H/HtCodestreamConstraints`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:H/HtCodestreamConstraints) | error |  |
| [`ST2067-21:2020:6.2.1.1/StoredSize`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.1.1/StoredSize) | error |  |
| [`ST2067-21:2023:6.2.1.1/StoredSize`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1.1/StoredSize) | error |  |
| [`ST2067-21:2026:7.2.1.2/StoredSize`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.2/StoredSize) | error |  |
| [`ST2067-21:2020:5.5.1/FrameNotOneCodestream`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.5.1/FrameNotOneCodestream) | error |  |
| [`ST2067-21:2023:5.5.1/FrameNotOneCodestream`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.5.1/FrameNotOneCodestream) | error |  |
| [`ST2067-21:2026:6.5.1/FrameNotOneCodestream`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.5.1/FrameNotOneCodestream) | error |  |
| [`ST2067-21:2020:6.1.1/CodestreamSubDescriptorMismatch`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.1.1/CodestreamSubDescriptorMismatch) | error |  |
| [`ST2067-21:2023:6.1.1/CodestreamSubDescriptorMismatch`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.1.1/CodestreamSubDescriptorMismatch) | error |  |
| [`ST2067-21:2026:7.1.2/CodestreamSubDescriptorMismatch`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.1.2/CodestreamSubDescriptorMismatch) | error |  |
| [`ST2067-21:2020:6.4.1/ComponentDepthValue`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.4.1/ComponentDepthValue) | error |  |
| [`ST2067-21:2023:6.4.1/ComponentDepthValue`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.4.1/ComponentDepthValue) | error |  |
| [`ST2067-21:2026:7.4.1/ComponentDepthValue`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.4.1/ComponentDepthValue) | error |  |
| [`ST2067-21:2020:6.1.1/WrappingNotP1`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.1.1/WrappingNotP1) | error |  |
| [`ST2067-21:2023:6.1.1/WrappingNotP1`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.1.1/WrappingNotP1) | error |  |
| [`ST2067-21:2026:7.1.2/WrappingNotP1`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.1.2/WrappingNotP1) | error |  |
| [`ST2067-21:2020:6.1.1/WrappingNotI1`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.1.1/WrappingNotI1) | error |  |
| [`ST2067-21:2023:6.1.1/WrappingNotI1`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.1.1/WrappingNotI1) | error |  |
| [`ST2067-21:2026:7.1.2/WrappingNotI1`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.1.2/WrappingNotI1) | error |  |
| [`ST2067-21:2020:6.1.1/PictureElementNumber`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.1.1/PictureElementNumber) | error |  |
| [`ST2067-21:2023:6.1.1/PictureElementNumber`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.1.1/PictureElementNumber) | error |  |
| [`ST2067-21:2026:7.1.2/PictureElementNumber`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.1.2/PictureElementNumber) | error |  |
| [`ST2067-21:2020:6.5.1/Jpeg2000SubDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.5.1/Jpeg2000SubDescriptorMissing) | error |  |
| [`ST2067-21:2023:6.5.1/Jpeg2000SubDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.5.1/Jpeg2000SubDescriptorMissing) | error |  |
| [`ST2067-21:2026:7.5.1/Jpeg2000SubDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.5.1/Jpeg2000SubDescriptorMissing) | error |  |
| [`ST2067-21:2020:6.1.1/DescriptorNotCdciOrRgba`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.1.1/DescriptorNotCdciOrRgba) | error |  |
| [`ST2067-21:2023:6.1.1/DescriptorNotCdciOrRgba`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.1.1/DescriptorNotCdciOrRgba) | error |  |
| [`ST2067-21:2026:7.1.2/DescriptorNotCdciOrRgba`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.1.2/DescriptorNotCdciOrRgba) | error |  |
| [`ST2067-21:2020:5.2.2.8/Sampling444`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.2.2.8/Sampling444) | error |  |
| [`ST2067-21:2023:5.2.2.8/Sampling444`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.2.2.8/Sampling444) | error |  |
| [`ST2067-21:2026:6.2.3.8/Sampling444`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.2.3.8/Sampling444) | error |  |
| [`ST2067-21:2020:5.2.2.8/Sampling422`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.2.2.8/Sampling422) | error |  |
| [`ST2067-21:2023:5.2.2.8/Sampling422`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.2.2.8/Sampling422) | error |  |
| [`ST2067-21:2026:6.2.3.8/Sampling422`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.2.3.8/Sampling422) | error |  |
| [`ST2067-21:2020:5.5.3/ComponentOrder`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.5.3/ComponentOrder) | error |  |
| [`ST2067-21:2023:5.5.3/ComponentOrder`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.5.3/ComponentOrder) | error |  |
| [`ST2067-21:2026:6.5.3/ComponentOrder`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.5.3/ComponentOrder) | error |  |
| [`ST2067-21:2020:6.1.1/RgbaDescriptorSubsampled`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.1.1/RgbaDescriptorSubsampled) | error |  |
| [`ST2067-21:2023:6.1.1/RgbaDescriptorSubsampled`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.1.1/RgbaDescriptorSubsampled) | error |  |
| [`ST2067-21:2026:7.1.2/RgbaDescriptorSubsampled`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.1.2/RgbaDescriptorSubsampled) | error |  |
| [`ST2067-21:2023:I/HtTlmMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:I/HtTlmMissing) | error |  |
| [`ST2067-21:2026:H/HtTlmMissing`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:H/HtTlmMissing) | error |  |
| [`ST2067-21:2023:I/HtPocPresent`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:I/HtPocPresent) | error |  |
| [`ST2067-21:2026:H/HtPocPresent`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:H/HtPocPresent) | error |  |
| [`ST2067-21:2023:I/HtPpmPresent`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:I/HtPpmPresent) | error |  |
| [`ST2067-21:2026:H/HtPpmPresent`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:H/HtPpmPresent) | error |  |
| [`ST2067-21:2023:I/HtTileParts`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:I/HtTileParts) | error |  |
| [`ST2067-21:2026:H/HtTileParts`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:H/HtTileParts) | error |  |
| [`ST2067-21:2023:I/HtParameterBAboveTable`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:I/HtParameterBAboveTable) | error |  |
| [`ST2067-21:2026:H/HtParameterBAboveTable`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:H/HtParameterBAboveTable) | error |  |
| [`ST2067-21:2023:I/HtParameterBBelowTable`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:I/HtParameterBBelowTable) | warning |  |
| [`ST2067-21:2026:H/HtParameterBBelowTable`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:H/HtParameterBBelowTable) | warning |  |
| [`ST2067-21:2016:5.3/CodestreamProfileNotListed`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:5.3/CodestreamProfileNotListed) | warning |  |
| [`ST2067-21:2020:5.5.2/CodestreamProfileNotListed`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.5.2/CodestreamProfileNotListed) | warning |  |
| [`ST2067-21:2023:5.5.2/CodestreamProfileNotListed`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.5.2/CodestreamProfileNotListed) | warning |  |
| [`ST2067-21:2026:6.5.2/CodestreamProfileNotListed`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.5.2/CodestreamProfileNotListed) | warning |  |
| [`ST2067-21:2016:5.3/CodestreamProfileConstraints`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:5.3/CodestreamProfileConstraints) | error |  |
| [`ST2067-21:2020:5.5.2/CodestreamProfileConstraints`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.5.2/CodestreamProfileConstraints) | error |  |
| [`ST2067-21:2023:5.5.2/CodestreamProfileConstraints`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.5.2/CodestreamProfileConstraints) | error |  |
| [`ST2067-21:2026:6.5.2/CodestreamProfileConstraints`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.5.2/CodestreamProfileConstraints) | error |  |
| [`ST2067-21:2016:5.3/OperatingLevelSamplingRate`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:5.3/OperatingLevelSamplingRate) | error |  |
| [`ST2067-21:2020:5.5.2/OperatingLevelSamplingRate`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.5.2/OperatingLevelSamplingRate) | error |  |
| [`ST2067-21:2023:5.5.2/OperatingLevelSamplingRate`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.5.2/OperatingLevelSamplingRate) | error |  |
| [`ST2067-21:2026:6.5.2/OperatingLevelSamplingRate`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.5.2/OperatingLevelSamplingRate) | error |  |
| [`ST2067-21:2016:5.3/OperatingLevelBitRate`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:5.3/OperatingLevelBitRate) | error |  |
| [`ST2067-21:2020:5.5.2/OperatingLevelBitRate`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.5.2/OperatingLevelBitRate) | error |  |
| [`ST2067-21:2023:5.5.2/OperatingLevelBitRate`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.5.2/OperatingLevelBitRate) | error |  |
| [`ST2067-21:2026:6.5.2/OperatingLevelBitRate`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.5.2/OperatingLevelBitRate) | error |  |
| [`ST2067-21:2020:5.2.2.4/InterlacedLinesOdd`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:5.2.2.4/InterlacedLinesOdd) | error |  |
| [`ST2067-21:2023:5.2.2.4/InterlacedLinesOdd`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:5.2.2.4/InterlacedLinesOdd) | error |  |
| [`ST2067-21:2026:6.2.3.4/InterlacedLinesOdd`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:6.2.3.4/InterlacedLinesOdd) | error |  |
| [`ST2067-21:2016:6.1.4/PictureEssenceCodingRsiz`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:6.1.4/PictureEssenceCodingRsiz) | error |  |
| [`ST2067-21:2020:6.2.5/PictureEssenceCodingRsiz`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.5/PictureEssenceCodingRsiz) | error |  |
| [`ST2067-21:2023:6.2.5/PictureEssenceCodingRsiz`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.5/PictureEssenceCodingRsiz) | error |  |
| [`ST2067-21:2026:7.2.5/PictureEssenceCodingRsiz`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.5/PictureEssenceCodingRsiz) | error |  |
| [`ST2067-21:2023:6.2.1/DisplayF2OffsetProgressive`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.1/DisplayF2OffsetProgressive) | warning |  |
| [`ST2067-21:2026:7.2.1.1/DisplayF2OffsetProgressive`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.1.1/DisplayF2OffsetProgressive) | warning |  |
| [`ST2067-21:2016:6.1.5/MasteringDisplayAllOrNone`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:6.1.5/MasteringDisplayAllOrNone) | error |  |
| [`ST2067-21:2020:6.2.7/MasteringDisplayAllOrNone`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.7/MasteringDisplayAllOrNone) | error |  |
| [`ST2067-21:2023:6.2.7/MasteringDisplayAllOrNone`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.7/MasteringDisplayAllOrNone) | error |  |
| [`ST2067-21:2026:7.2.7/MasteringDisplayAllOrNone`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.7/MasteringDisplayAllOrNone) | error |  |
| [`ST2067-21:2016:6.1.5/MasteringDisplayNotAllowed`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:6.1.5/MasteringDisplayNotAllowed) | error |  |
| [`ST2067-21:2020:6.2.7/MasteringDisplayNotAllowed`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:6.2.7/MasteringDisplayNotAllowed) | error |  |
| [`ST2067-21:2023:6.2.7/MasteringDisplayNotAllowed`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:6.2.7/MasteringDisplayNotAllowed) | error |  |
| [`ST2067-21:2026:7.2.7/MasteringDisplayNotAllowed`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:7.2.7/MasteringDisplayNotAllowed) | error |  |
| [`ST2067-21:2016:C.2/ColorPrimaryValue`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:C.2/ColorPrimaryValue) | error |  |
| [`ST2067-21:2020:B.2/ColorPrimaryValue`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:B.2/ColorPrimaryValue) | error |  |
| [`ST2067-21:2023:B.2/ColorPrimaryValue`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:B.2/ColorPrimaryValue) | error |  |
| [`ST2067-21:2026:B.2/ColorPrimaryValue`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:B.2/ColorPrimaryValue) | error |  |
| [`ST2067-21:2016:C.2/ThreeColorPrimariesCount`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:C.2/ThreeColorPrimariesCount) | error |  |
| [`ST2067-21:2020:B.2/ThreeColorPrimariesCount`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:B.2/ThreeColorPrimariesCount) | error |  |
| [`ST2067-21:2023:B.2/ThreeColorPrimariesCount`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:B.2/ThreeColorPrimariesCount) | error |  |
| [`ST2067-21:2026:B.2/ThreeColorPrimariesCount`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:B.2/ThreeColorPrimariesCount) | error |  |
| [`ST2067-21:2016:C.2/MasteringDisplayPrimariesOrder`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2016:C.2/MasteringDisplayPrimariesOrder) | warning |  |
| [`ST2067-21:2020:B.2/MasteringDisplayPrimariesOrder`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2020:B.2/MasteringDisplayPrimariesOrder) | warning |  |
| [`ST2067-21:2023:B.2/MasteringDisplayPrimariesOrder`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2023:B.2/MasteringDisplayPrimariesOrder) | warning |  |
| [`ST2067-21:2026:B.2/MasteringDisplayPrimariesOrder`](/imferno/pr-329/reference/requirements/st2067-21#ST2067-21:2026:B.2/MasteringDisplayPrimariesOrder) | warning |  |



## SMPTE ST 2067-50 — Application #5 ACES

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2067-50:2018:9.1/ApplicationIdentification`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:9.1/ApplicationIdentification) | error |  |
| [`ST2067-50:2018:8.2.1/ImageDescriptorNotRgba`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:8.2.1/ImageDescriptorNotRgba) | error |  |
| [`ST2067-50:2018:8.2.1/EssenceContainer`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:8.2.1/EssenceContainer) | error |  |
| [`ST2067-50:2018:5.2/PictureEssenceCoding`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:5.2/PictureEssenceCoding) | error |  |
| [`ST2067-50:2018:5.2/TransferCharacteristic`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:5.2/TransferCharacteristic) | error |  |
| [`ST2067-50:2018:5.2/ColorPrimaries`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:5.2/ColorPrimaries) | error |  |
| [`ST2067-50:2018:5.2/DescriptorItemNotAllowed`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:5.2/DescriptorItemNotAllowed) | error |  |
| [`ST2067-50:2018:5.2/FrameLayout`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:5.2/FrameLayout) | error |  |
| [`ST2067-50:2018:5.2/SampledArea`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:5.2/SampledArea) | error |  |
| [`ST2067-50:2018:5.2/VideoLineMap`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:5.2/VideoLineMap) | error |  |
| [`ST2067-50:2018:5.2/ScanningDirection`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:5.2/ScanningDirection) | error |  |
| [`ST2067-50:2018:5.2/PixelLayout`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:5.2/PixelLayout) | error |  |
| [`ST2067-50:2018:5.2/ContainerConstraintsSubDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:5.2/ContainerConstraintsSubDescriptorMissing) | error |  |
| [`ST2067-50:2018:6.3.3/FrameRate`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:6.3.3/FrameRate) | error |  |
| [`ST2067-50:2018:9.2/HomogeneousImageEssence`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:9.2/HomogeneousImageEssence) | error |  |
| [`ST2067-50:2018:9.4/SegmentDuration`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:9.4/SegmentDuration) | error |  |
| [`ST2067-50:2018:8.2.4.1/MasteringDisplayItems`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:8.2.4.1/MasteringDisplayItems) | error |  |
| [`ST2067-50:2018:8.2.1/TargetFrameCount`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:8.2.1/TargetFrameCount) | error |  |
| [`ST2067-50:2018:8.2.5.3/TargetFrameItemsMissing`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:8.2.5.3/TargetFrameItemsMissing) | error |  |
| [`ST2067-50:2018:8.2.5.4/TargetFrameAncillaryResourceId`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:8.2.5.4/TargetFrameAncillaryResourceId) | error |  |
| [`ST2067-50:2018:8.2.5.5/TargetFrameMediaType`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:8.2.5.5/TargetFrameMediaType) | error |  |
| [`ST2067-50:2018:8.2.5.6/TargetFrameIndex`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:8.2.5.6/TargetFrameIndex) | error |  |
| [`ST2067-50:2018:8.2.5.9/TargetFrameAcesReference`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:8.2.5.9/TargetFrameAcesReference) | error |  |
| [`ST2067-50:2018:8.2.5.10/TargetFrameViewingEnvironment`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:8.2.5.10/TargetFrameViewingEnvironment) | error |  |
| [`ST2067-50:2018:8.2.1/TargetFrameStreamMissing`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:8.2.1/TargetFrameStreamMissing) | error |  |
| [`ST2067-50:2018:8.2.5.1/TargetFrameSubDescriptorCount`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:8.2.5.1/TargetFrameSubDescriptorCount) | error |  |
| [`ST2067-50:2018:7.2/TargetFrameFileFormat`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:7.2/TargetFrameFileFormat) | error |  |
| [`ST2067-50:2018:B.1/TargetFrameNotPng`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:B.1/TargetFrameNotPng) | error |  |
| [`ST2067-50:2018:B.2/TargetFramePng`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:B.2/TargetFramePng) | error |  |
| [`ST2067-50:2018:C.1/TargetFrameTiffHeader`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:C.1/TargetFrameTiffHeader) | error |  |
| [`ST2067-50:2018:C.2/TargetFrameTiffFields`](/imferno/pr-329/reference/requirements/st2067-50#ST2067-50:2018:C.2/TargetFrameTiffFields) | error |  |



## SMPTE ST 2067-201 — IAB Level 0 Plug-in

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2067-201:2019:5.9/CodecForbidden`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/CodecForbidden) | error |  |
| [`ST2067-201:2021:5.9/CodecForbidden`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.9/CodecForbidden) | error |  |
| [`ST2067-201:2026:5.9/CodecForbidden`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.9/CodecForbidden) | error |  |
| [`ST2067-201:2019:5.9/ElectrospatialFormulationInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/ElectrospatialFormulationInvalid) | error |  |
| [`ST2067-201:2021:5.9/ElectrospatialFormulationInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.9/ElectrospatialFormulationInvalid) | error |  |
| [`ST2067-201:2026:5.9/ElectrospatialFormulationInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.9/ElectrospatialFormulationInvalid) | error |  |
| [`ST2067-201:2019:5.9/QuantizationBitsMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/QuantizationBitsMissing) | error |  |
| [`ST2067-201:2021:5.9/QuantizationBitsMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.9/QuantizationBitsMissing) | error |  |
| [`ST2067-201:2026:5.9/QuantizationBitsMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.9/QuantizationBitsMissing) | error |  |
| [`ST2067-201:2019:5.9/QuantizationBitsInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/QuantizationBitsInvalid) | error |  |
| [`ST2067-201:2021:5.9/QuantizationBitsInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.9/QuantizationBitsInvalid) | error |  |
| [`ST2067-201:2026:5.9/QuantizationBitsInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.9/QuantizationBitsInvalid) | error |  |
| [`ST2067-201:2019:5.9/ContainerFormatMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/ContainerFormatMissing) | error |  |
| [`ST2067-201:2021:5.9/ContainerFormatMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.9/ContainerFormatMissing) | error |  |
| [`ST2067-201:2026:5.9/ContainerFormatMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.9/ContainerFormatMissing) | error |  |
| [`ST2067-201:2019:5.9/EssenceContainerInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/EssenceContainerInvalid) | error |  |
| [`ST2067-201:2021:5.9/EssenceContainerInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.9/EssenceContainerInvalid) | error |  |
| [`ST2067-201:2026:5.9/EssenceContainerInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.9/EssenceContainerInvalid) | error |  |
| [`ST2067-201:2019:5.9/AudioSamplingRateMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/AudioSamplingRateMissing) | error |  |
| [`ST2067-201:2021:5.9/AudioSamplingRateMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.9/AudioSamplingRateMissing) | error |  |
| [`ST2067-201:2026:5.9/AudioSamplingRateMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.9/AudioSamplingRateMissing) | error |  |
| [`ST2067-201:2019:5.9/AudioSamplingRateInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/AudioSamplingRateInvalid) | error |  |
| [`ST2067-201:2021:5.9/AudioSamplingRateInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.9/AudioSamplingRateInvalid) | error |  |
| [`ST2067-201:2026:5.9/AudioSamplingRateInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.9/AudioSamplingRateInvalid) | error |  |
| [`ST2067-201:2019:5.9/SoundCompressionMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/SoundCompressionMissing) | error |  |
| [`ST2067-201:2021:5.9/SoundCompressionMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.9/SoundCompressionMissing) | error |  |
| [`ST2067-201:2026:5.9/SoundCompressionMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.9/SoundCompressionMissing) | error |  |
| [`ST2067-201:2019:5.9/SoundCompressionInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/SoundCompressionInvalid) | error |  |
| [`ST2067-201:2021:5.9/SoundCompressionInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.9/SoundCompressionInvalid) | error |  |
| [`ST2067-201:2026:5.9/SoundCompressionInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.9/SoundCompressionInvalid) | error |  |
| [`ST2067-201:2019:5.9/ChannelCountNotZero`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/ChannelCountNotZero) | error |  |
| [`ST2067-201:2019:5.10.2/SubDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.10.2/SubDescriptorMissing) | error |  |
| [`ST2067-201:2021:5.10.2/SubDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.10.2/SubDescriptorMissing) | error |  |
| [`ST2067-201:2026:5.10.2/SubDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.10.2/SubDescriptorMissing) | error |  |
| [`ST2067-201:2019:5.10.4/MCATagSymbolMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.10.4/MCATagSymbolMissing) | error |  |
| [`ST2067-201:2021:5.10.4/MCATagSymbolMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.10.4/MCATagSymbolMissing) | error |  |
| [`ST2067-201:2026:5.10.4/MCATagSymbolMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.10.4/MCATagSymbolMissing) | error |  |
| [`ST2067-201:2019:5.10.4/MCATagSymbolInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.10.4/MCATagSymbolInvalid) | error |  |
| [`ST2067-201:2021:5.10.4/MCATagSymbolInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.10.4/MCATagSymbolInvalid) | error |  |
| [`ST2067-201:2026:5.10.4/MCATagSymbolInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.10.4/MCATagSymbolInvalid) | error |  |
| [`ST2067-201:2019:5.10.3/MCATagNameMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.10.3/MCATagNameMissing) | error |  |
| [`ST2067-201:2021:5.10.3/MCATagNameMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.10.3/MCATagNameMissing) | error |  |
| [`ST2067-201:2026:5.10.3/MCATagNameMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.10.3/MCATagNameMissing) | error |  |
| [`ST2067-201:2019:5.10.4/MCATagNameInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.10.4/MCATagNameInvalid) | error |  |
| [`ST2067-201:2021:5.10.4/MCATagNameInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.10.4/MCATagNameInvalid) | error |  |
| [`ST2067-201:2026:5.10.4/MCATagNameInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.10.4/MCATagNameInvalid) | error |  |
| [`ST2067-201:2019:5.10.4/MCALabelDictionaryIDMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.10.4/MCALabelDictionaryIDMissing) | error |  |
| [`ST2067-201:2021:5.10.4/MCALabelDictionaryIDMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.10.4/MCALabelDictionaryIDMissing) | error |  |
| [`ST2067-201:2026:5.10.4/MCALabelDictionaryIDMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.10.4/MCALabelDictionaryIDMissing) | error |  |
| [`ST2067-201:2019:5.10.4/MCALabelDictionaryIDInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.10.4/MCALabelDictionaryIDInvalid) | error |  |
| [`ST2067-201:2021:5.10.4/MCALabelDictionaryIDInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.10.4/MCALabelDictionaryIDInvalid) | error |  |
| [`ST2067-201:2026:5.10.4/MCALabelDictionaryIDInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.10.4/MCALabelDictionaryIDInvalid) | error |  |
| [`ST2067-201:2019:6.2/IABSequenceNoResources`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:6.2/IABSequenceNoResources) | error |  |
| [`ST2067-201:2021:6.2/IABSequenceNoResources`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:6.2/IABSequenceNoResources) | error |  |
| [`ST2067-201:2026:6.2.1/IABSequenceNoResources`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:6.2.1/IABSequenceNoResources) | error |  |
| [`ST2067-201:2019:6.2/IABSequenceSourceEncodingInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:6.2/IABSequenceSourceEncodingInvalid) | error |  |
| [`ST2067-201:2021:6.2/IABSequenceSourceEncodingInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:6.2/IABSequenceSourceEncodingInvalid) | error |  |
| [`ST2067-201:2026:6.2.1/IABSequenceSourceEncodingInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:6.2.1/IABSequenceSourceEncodingInvalid) | error |  |
| [`ST2067-201:2019:5.10.2/ForbiddenMCASubDescriptor`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.10.2/ForbiddenMCASubDescriptor) | error |  |
| [`ST2067-201:2021:5.10.2/ForbiddenMCASubDescriptor`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.10.2/ForbiddenMCASubDescriptor) | error |  |
| [`ST2067-201:2026:5.10.2/ForbiddenMCASubDescriptor`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.10.2/ForbiddenMCASubDescriptor) | error |  |
| [`ST2067-201:2019:5.10.2/SubDescriptorDuplicate`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.10.2/SubDescriptorDuplicate) | error |  |
| [`ST2067-201:2021:5.10.2/SubDescriptorDuplicate`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.10.2/SubDescriptorDuplicate) | error |  |
| [`ST2067-201:2026:5.10.2/SubDescriptorDuplicate`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.10.2/SubDescriptorDuplicate) | error |  |
| [`ST2067-201:2019:C.2/MCAChannelIDForbidden`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:C.2/MCAChannelIDForbidden) | error |  |
| [`ST2067-201:2021:C.2/MCAChannelIDForbidden`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:C.2/MCAChannelIDForbidden) | error |  |
| [`ST2067-201:2026:C.2/MCAChannelIDForbidden`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:C.2/MCAChannelIDForbidden) | error |  |
| [`ST2067-201:2019:6.2/EditRateNotIntegerMultiple`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:6.2/EditRateNotIntegerMultiple) | error |  |
| [`ST2067-201:2021:6.2/EditRateNotIntegerMultiple`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:6.2/EditRateNotIntegerMultiple) | error |  |
| [`ST2067-201:2026:6.2.1/EditRateNotIntegerMultiple`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:6.2.1/EditRateNotIntegerMultiple) | error |  |
| [`ST2067-201:2019:6.2/ResourceEditRateNotSampleRate`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:6.2/ResourceEditRateNotSampleRate) | error |  |
| [`ST2067-201:2021:6.2/ResourceEditRateNotSampleRate`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:6.2/ResourceEditRateNotSampleRate) | error |  |
| [`ST2067-201:2026:6.2.1/ResourceEditRateNotSampleRate`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:6.2.1/ResourceEditRateNotSampleRate) | error |  |
| [`ST2067-201:2026:5.10.2/IabChannelSubDescriptorRecommended`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.10.2/IabChannelSubDescriptorRecommended) | info |  |
| [`ST2067-201:2019:5.2/ConformsToSpecificationsMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.2/ConformsToSpecificationsMissing) | error |  |
| [`ST2067-201:2021:5.2/ConformsToSpecificationsMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.2/ConformsToSpecificationsMissing) | error |  |
| [`ST2067-201:2026:5.2/ConformsToSpecificationsMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.2/ConformsToSpecificationsMissing) | error |  |
| [`ST2067-201:2019:5.2/ConformsToSpecificationsInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.2/ConformsToSpecificationsInvalid) | error |  |
| [`ST2067-201:2021:5.2/ConformsToSpecificationsInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.2/ConformsToSpecificationsInvalid) | error |  |
| [`ST2067-201:2026:5.2/ConformsToSpecificationsInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.2/ConformsToSpecificationsInvalid) | error |  |
| [`ST2067-201:2019:6.2.1/EssenceNotHomogeneous`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:6.2.1/EssenceNotHomogeneous) | error |  |
| [`ST2067-201:2021:6.2.1/EssenceNotHomogeneous`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:6.2.1/EssenceNotHomogeneous) | error |  |
| [`ST2067-201:2026:6.2.2/EssenceNotHomogeneous`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:6.2.2/EssenceNotHomogeneous) | error |  |
| [`ST2067-201:2019:5.4/EssenceTrackNotSound`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.4/EssenceTrackNotSound) | error |  |
| [`ST2067-201:2021:5.4/EssenceTrackNotSound`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.4/EssenceTrackNotSound) | error |  |
| [`ST2067-201:2026:5.4/EssenceTrackNotSound`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.4/EssenceTrackNotSound) | error |  |
| [`ST2067-201:2019:5.4/EssenceTrackEditRateNotSampleRate`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.4/EssenceTrackEditRateNotSampleRate) | error |  |
| [`ST2067-201:2021:5.4/EssenceTrackEditRateNotSampleRate`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.4/EssenceTrackEditRateNotSampleRate) | error |  |
| [`ST2067-201:2026:5.4/EssenceTrackEditRateNotSampleRate`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.4/EssenceTrackEditRateNotSampleRate) | error |  |
| [`ST2067-201:2019:5.5/EssenceElementInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.5/EssenceElementInvalid) | error |  |
| [`ST2067-201:2021:5.5/EssenceElementInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.5/EssenceElementInvalid) | error |  |
| [`ST2067-201:2026:5.5/EssenceElementInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.5/EssenceElementInvalid) | error |  |
| [`ST2067-201:2019:5.7/IndexEditRateMismatch`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.7/IndexEditRateMismatch) | error |  |
| [`ST2067-201:2021:5.7/IndexEditRateMismatch`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.7/IndexEditRateMismatch) | error |  |
| [`ST2067-201:2026:5.7.1/IndexEditRateMismatch`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.7.1/IndexEditRateMismatch) | error |  |
| [`ST2067-201:2026:5.7.2/IndexStreamOffsetWithoutKL`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.7.2/IndexStreamOffsetWithoutKL) | error |  |
| [`ST2067-201:2019:5.9/DescriptorNotSingle`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/DescriptorNotSingle) | error |  |
| [`ST2067-201:2021:5.9/DescriptorNotSingle`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.9/DescriptorNotSingle) | error |  |
| [`ST2067-201:2026:5.9/DescriptorNotSingle`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.9/DescriptorNotSingle) | error |  |
| [`ST2067-201:2019:5.9/SampleRateNotBitstreamFrameRate`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/SampleRateNotBitstreamFrameRate) | error |  |
| [`ST2067-201:2021:5.9/SampleRateNotBitstreamFrameRate`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.9/SampleRateNotBitstreamFrameRate) | error |  |
| [`ST2067-201:2026:5.9/SampleRateNotBitstreamFrameRate`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.9/SampleRateNotBitstreamFrameRate) | error |  |
| [`ST2067-201:2019:5.9/AudioSamplingRateNotBitstream`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/AudioSamplingRateNotBitstream) | error |  |
| [`ST2067-201:2021:5.9/AudioSamplingRateNotBitstream`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.9/AudioSamplingRateNotBitstream) | error |  |
| [`ST2067-201:2026:5.9/AudioSamplingRateNotBitstream`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.9/AudioSamplingRateNotBitstream) | error |  |
| [`ST2067-201:2019:5.9/QuantizationBitsNotBitstream`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/QuantizationBitsNotBitstream) | error |  |
| [`ST2067-201:2021:5.9/QuantizationBitsNotBitstream`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.9/QuantizationBitsNotBitstream) | error |  |
| [`ST2067-201:2026:5.9/QuantizationBitsNotBitstream`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.9/QuantizationBitsNotBitstream) | error |  |
| [`ST2067-201:2019:5.6/BitstreamCharacteristicsChange`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.6/BitstreamCharacteristicsChange) | error |  |
| [`ST2067-201:2021:5.6/BitstreamCharacteristicsChange`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.6/BitstreamCharacteristicsChange) | error |  |
| [`ST2067-201:2026:5.6.1/BitstreamCharacteristicsChange`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.6.1/BitstreamCharacteristicsChange) | error |  |
| [`ST2067-201:2019:5.6.1/BitstreamBitDepthNot24`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.6.1/BitstreamBitDepthNot24) | error |  |
| [`ST2067-201:2021:5.6.1/BitstreamBitDepthNot24`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.6.1/BitstreamBitDepthNot24) | error |  |
| [`ST2067-201:2026:5.6.2/BitstreamBitDepthNot24`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.6.2/BitstreamBitDepthNot24) | error |  |
| [`ST2067-201:2019:5.3/BitstreamFrameInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.3/BitstreamFrameInvalid) | error |  |
| [`ST2067-201:2021:5.3/BitstreamFrameInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.3/BitstreamFrameInvalid) | error |  |
| [`ST2067-201:2026:5.3/BitstreamFrameInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.3/BitstreamFrameInvalid) | error |  |
| [`ST2067-201:2019:5.4/EditUnitNotOneFrame`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.4/EditUnitNotOneFrame) | error |  |
| [`ST2067-201:2021:5.4/EditUnitNotOneFrame`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.4/EditUnitNotOneFrame) | error |  |
| [`ST2067-201:2026:5.4/EditUnitNotOneFrame`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.4/EditUnitNotOneFrame) | error |  |
| [`ST2067-201:2019:6.2.1/BitstreamNotHomogeneous`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:6.2.1/BitstreamNotHomogeneous) | error |  |
| [`ST2067-201:2021:6.2.1/BitstreamNotHomogeneous`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:6.2.1/BitstreamNotHomogeneous) | error |  |
| [`ST2067-201:2026:6.2.2/BitstreamNotHomogeneous`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:6.2.2/BitstreamNotHomogeneous) | error |  |
| [`ST2067-201:2019:5.6.1/AudioDataNotPCM`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.6.1/AudioDataNotPCM) | error |  |
| [`ST2067-201:2021:5.6.1/AudioDataNotPCM`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.6.1/AudioDataNotPCM) | error |  |
| [`ST2067-201:2026:5.6.2/AudioDataNotPCM`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.6.2/AudioDataNotPCM) | error |  |
| [`ST2067-201:2019:5.6.2.1/BedCountChanges`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.6.2.1/BedCountChanges) | error |  |
| [`ST2067-201:2021:5.6.2.1/BedCountChanges`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.6.2.1/BedCountChanges) | error |  |
| [`ST2067-201:2026:5.6.3.2/BedCountChanges`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.6.3.2/BedCountChanges) | error |  |
| [`ST2067-201:2019:5.6.2.1/BedMetaIDNotMatched`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.6.2.1/BedMetaIDNotMatched) | error |  |
| [`ST2067-201:2021:5.6.2.1/BedMetaIDNotMatched`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.6.2.1/BedMetaIDNotMatched) | error |  |
| [`ST2067-201:2026:5.6.3.2/BedMetaIDNotMatched`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.6.3.2/BedMetaIDNotMatched) | error |  |
| [`ST2067-201:2026:5.8.2/MaxObjectCountExceeded`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.8.2/MaxObjectCountExceeded) | error |  |
| [`ST2067-201:2026:5.8.2/MaxObjectCountAboveFrames`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.8.2/MaxObjectCountAboveFrames) | warning |  |
| [`ST2067-201:2019:5.6.2.1/BedFieldsDiffer`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.6.2.1/BedFieldsDiffer) | error |  |
| [`ST2067-201:2021:5.6.2.1/BedFieldsDiffer`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.6.2.1/BedFieldsDiffer) | error |  |
| [`ST2067-201:2026:5.6.3.2/BedFieldsDiffer`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.6.3.2/BedFieldsDiffer) | error |  |
| [`ST2067-201:2026:5.6.3.5/ObjectFieldsDiffer`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.6.3.5/ObjectFieldsDiffer) | error |  |
| [`ST2067-201:2019:5.6.2.1/DefinitionChildUsed`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.6.2.1/DefinitionChildUsed) | error |  |
| [`ST2067-201:2021:5.6.2.1/DefinitionChildUsed`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.6.2.1/DefinitionChildUsed) | error |  |
| [`ST2067-201:2026:5.6.3.2/DefinitionChildUsed`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.6.3.2/DefinitionChildUsed) | error |  |
| [`ST2067-201:2019:5.6.2.1/DefinitionChildPresent`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.6.2.1/DefinitionChildPresent) | warning |  |
| [`ST2067-201:2021:5.6.2.1/DefinitionChildPresent`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.6.2.1/DefinitionChildPresent) | warning |  |
| [`ST2067-201:2026:5.6.3.2/DefinitionChildPresent`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.6.3.2/DefinitionChildPresent) | warning |  |
| [`ST2067-201:2019:5.6.2.2/BedRemapPresent`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.6.2.2/BedRemapPresent) | error |  |
| [`ST2067-201:2021:5.6.2.2/BedRemapPresent`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.6.2.2/BedRemapPresent) | error |  |
| [`ST2067-201:2026:5.6.3.3/BedRemapPresent`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.6.3.3/BedRemapPresent) | error |  |
| [`ST2067-201:2019:5.6.2.3/ConditionalNotAlwaysUse`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.6.2.3/ConditionalNotAlwaysUse) | error |  |
| [`ST2067-201:2021:5.6.2.3/ConditionalNotAlwaysUse`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.6.2.3/ConditionalNotAlwaysUse) | error |  |
| [`ST2067-201:2026:5.6.3.4/ConditionalNotAlwaysUse`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.6.3.4/ConditionalNotAlwaysUse) | error |  |
| [`ST2067-201:2019:5.6.2.3/ConditionalUseCaseUnlisted`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.6.2.3/ConditionalUseCaseUnlisted) | warning |  |
| [`ST2067-201:2021:5.6.2.3/ConditionalUseCaseUnlisted`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.6.2.3/ConditionalUseCaseUnlisted) | warning |  |
| [`ST2067-201:2026:5.6.3.4/ConditionalUseCaseUnlisted`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.6.3.4/ConditionalUseCaseUnlisted) | warning |  |
| [`ST2067-201:2026:5.10.2/IabChannelSubDescriptorsNotPerChannel`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.10.2/IabChannelSubDescriptorsNotPerChannel) | warning |  |
| [`ST2067-201:2019:5.9/ReferenceItemMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.9/ReferenceItemMissing) | warning |  |
| [`ST2067-201:2021:5.9/ReferenceItemMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.9/ReferenceItemMissing) | warning |  |
| [`ST2067-201:2026:5.9/ReferenceItemMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.9/ReferenceItemMissing) | warning |  |
| [`ST2067-201:2019:5.10.3/SoundfieldLabelItemMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:5.10.3/SoundfieldLabelItemMissing) | warning |  |
| [`ST2067-201:2021:5.10.3/SoundfieldLabelItemMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:5.10.3/SoundfieldLabelItemMissing) | warning |  |
| [`ST2067-201:2026:5.10.3/SoundfieldLabelItemMissing`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.10.3/SoundfieldLabelItemMissing) | warning |  |
| [`ST2067-201:2026:5.10.3/MCAContentInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.10.3/MCAContentInvalid) | error |  |
| [`ST2067-201:2026:5.10.3/MCAUseClassInvalid`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.10.3/MCAUseClassInvalid) | error |  |
| [`ST2067-201:2026:5.10.3/MCAUseClassNotForContent`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:5.10.3/MCAUseClassNotForContent) | error |  |
| [`ST2067-201:2019:B/ConformsToSpecificationsRepeated`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2019:B/ConformsToSpecificationsRepeated) | error |  |
| [`ST2067-201:2021:B/ConformsToSpecificationsRepeated`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2021:B/ConformsToSpecificationsRepeated) | error |  |
| [`ST2067-201:2026:B/ConformsToSpecificationsRepeated`](/imferno/pr-329/reference/requirements/st2067-201#ST2067-201:2026:B/ConformsToSpecificationsRepeated) | error |  |



## SMPTE ST 2067-202 — ISXD Plug-in

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2067-202:2023:9.2/NamespaceUriMissing`](/imferno/pr-329/reference/requirements/st2067-202#ST2067-202:2023:9.2/NamespaceUriMissing) | error |  |
| [`ST2067-202:2023:6/ISXDSequenceNoResources`](/imferno/pr-329/reference/requirements/st2067-202#ST2067-202:2023:6/ISXDSequenceNoResources) | error |  |
| [`ST2067-202:2023:6/ISXDSequenceSourceEncodingInvalid`](/imferno/pr-329/reference/requirements/st2067-202#ST2067-202:2023:6/ISXDSequenceSourceEncodingInvalid) | error |  |
| [`ST2067-202:2023:6/NamespaceUriMismatch`](/imferno/pr-329/reference/requirements/st2067-202#ST2067-202:2023:6/NamespaceUriMismatch) | error |  |
| [`ST2067-202:2023:6/EditRateMismatch`](/imferno/pr-329/reference/requirements/st2067-202#ST2067-202:2023:6/EditRateMismatch) | error |  |
| [`ST2067-202:2023:6/ISXDVirtualTrackMissing`](/imferno/pr-329/reference/requirements/st2067-202#ST2067-202:2023:6/ISXDVirtualTrackMissing) | error |  |
| [`ST2067-202:2023:9.3/DataEssenceCodingMissing`](/imferno/pr-329/reference/requirements/st2067-202#ST2067-202:2023:9.3/DataEssenceCodingMissing) | error |  |
| [`ST2067-202:2023:9.3/DataEssenceCodingInvalid`](/imferno/pr-329/reference/requirements/st2067-202#ST2067-202:2023:9.3/DataEssenceCodingInvalid) | error |  |
| [`ST2067-202:2023:9.1/EssenceContainerInvalid`](/imferno/pr-329/reference/requirements/st2067-202#ST2067-202:2023:9.1/EssenceContainerInvalid) | error |  |
| [`ST2067-202:2023:7.1/ContainerConstraintsSubDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-202#ST2067-202:2023:7.1/ContainerConstraintsSubDescriptorMissing) | error |  |
| [`ST2067-202:2023:8.1/DataElementKeyInvalid`](/imferno/pr-329/reference/requirements/st2067-202#ST2067-202:2023:8.1/DataElementKeyInvalid) | error |  |
| [`ST2067-202:2023:7.4/DataItemNotSingleElement`](/imferno/pr-329/reference/requirements/st2067-202#ST2067-202:2023:7.4/DataItemNotSingleElement) | error |  |
| [`ST2067-202:2023:5.3/DocumentNotXml`](/imferno/pr-329/reference/requirements/st2067-202#ST2067-202:2023:5.3/DocumentNotXml) | error |  |
| [`ST2067-202:2023:5.3/DocumentRootNotIdentical`](/imferno/pr-329/reference/requirements/st2067-202#ST2067-202:2023:5.3/DocumentRootNotIdentical) | error |  |
| [`ST2067-202:2023:8.3/DocumentNamespaceMismatch`](/imferno/pr-329/reference/requirements/st2067-202#ST2067-202:2023:8.3/DocumentNamespaceMismatch) | error |  |



## SMPTE ST 2067-203 — MGA S-ADM Audio Plug-in

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2067-203:2023:6.3.2/SequenceResourceNotTrackFile`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:6.3.2/SequenceResourceNotTrackFile) | error |  |
| [`ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetMissing`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetMissing) | error |  |
| [`ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetDuplicate`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetDuplicate) | error |  |
| [`ST2067-203:2023:6.3.4.2/VirtualTrackParameterSetIdDuplicate`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:6.3.4.2/VirtualTrackParameterSetIdDuplicate) | error |  |
| [`ST2067-203:2023:6.3.4.3/VirtualTrackParameterSetOrphaned`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:6.3.4.3/VirtualTrackParameterSetOrphaned) | error |  |
| [`ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetInvalid`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:6.3.4.1/VirtualTrackParameterSetInvalid) | error |  |
| [`ST2067-203:2023:6.3.4.4/OperationalModeUnknown`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:6.3.4.4/OperationalModeUnknown) | error |  |
| [`ST2067-203:2023:7.1/OperationalModeNotRecognized`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:7.1/OperationalModeNotRecognized) | warning |  |
| [`ST2067-203:2023:6.3.4.5/SoundfieldGroupSelectorDuplicate`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:6.3.4.5/SoundfieldGroupSelectorDuplicate) | error |  |
| [`ST2067-203:2023:6.3.5.2/SoundfieldGroupSelectorResourceIdOrphaned`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:6.3.5.2/SoundfieldGroupSelectorResourceIdOrphaned) | error |  |
| [`ST2067-203:2023:6.3.4.5/SoundfieldGroupLinkIdDuplicate`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:6.3.4.5/SoundfieldGroupLinkIdDuplicate) | error |  |
| [`ST2067-203:2023:6.3.3/EditRateNotHomogeneous`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:6.3.3/EditRateNotHomogeneous) | error |  |
| [`ST2067-203:2023:6.3.2/EditRateNotMultipleOfMainImage`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:6.3.2/EditRateNotMultipleOfMainImage) | error |  |
| [`ST2067-203:2023:5.1/TrackFileNotMGA`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.1/TrackFileNotMGA) | error |  |
| [`ST2067-203:2023:5.5.1/TrackFileAudioSampleRate`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.5.1/TrackFileAudioSampleRate) | error |  |
| [`ST2067-203:2023:5.5.1/TrackFileQuantizationBits`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.5.1/TrackFileQuantizationBits) | error |  |
| [`ST2067-203:2023:5.5.1/TrackFileSoundCompression`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.5.1/TrackFileSoundCompression) | error |  |
| [`ST2067-203:2023:5.5.1/TrackFileReferenceItemMissing`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.5.1/TrackFileReferenceItemMissing) | warning |  |
| [`ST2067-203:2023:5.5.1/TrackFileElectrospatialFormulation`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.5.1/TrackFileElectrospatialFormulation) | error |  |
| [`ST2067-203:2023:5.2/IndexTableRandomAccess`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.2/IndexTableRandomAccess) | error |  |
| [`ST2067-203:2023:5.4/TrackFileNotClipWrapped`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.4/TrackFileNotClipWrapped) | error |  |
| [`ST2067-203:2023:5.1/ContainerConstraintsSubDescriptorMissing`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.1/ContainerConstraintsSubDescriptorMissing) | error |  |
| [`ST2067-203:2023:4.2/SADMSectionCount`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:4.2/SADMSectionCount) | error |  |
| [`ST2067-203:2023:4.2/SADMSectionIdentifier`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:4.2/SADMSectionIdentifier) | error |  |
| [`ST2067-203:2023:4.2/SADMSectionNotFirst`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:4.2/SADMSectionNotFirst) | error |  |
| [`ST2067-203:2023:4.2/AudioMetadataPackUsed`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:4.2/AudioMetadataPackUsed) | error |  |
| [`ST2067-203:2023:5.1/SADMSubDescriptorMismatch`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.1/SADMSubDescriptorMismatch) | error |  |
| [`ST2067-203:2023:5.5.2/SADMProfileLevelULBatchMissing`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.5.2/SADMProfileLevelULBatchMissing) | warning |  |
| [`ST2067-203:2023:5.6.1/ForbiddenMCASubDescriptor`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.6.1/ForbiddenMCASubDescriptor) | error |  |
| [`ST2067-203:2023:5.6.1/SoundfieldGroupLabelForSupplementalSection`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.6.1/SoundfieldGroupLabelForSupplementalSection) | error |  |
| [`ST2067-203:2023:5.6.2/SoundfieldGroupLabelValue`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.6.2/SoundfieldGroupLabelValue) | error |  |
| [`ST2067-203:2023:5.6.2/MCATagNameMissing`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.6.2/MCATagNameMissing) | error |  |
| [`ST2067-203:2023:5.6.2/MCAChannelIDPresent`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.6.2/MCAChannelIDPresent) | error |  |
| [`ST2067-203:2023:5.6.2/SoundfieldGroupLabelItemMissing`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:5.6.2/SoundfieldGroupLabelItemMissing) | warning |  |
| [`ST2067-203:2023:6.3.2/ResourceEditRateNotTrackFile`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:6.3.2/ResourceEditRateNotTrackFile) | error |  |
| [`ST2067-203:2023:6.3.3/AudioSampleRateNotHomogeneous`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:6.3.3/AudioSampleRateNotHomogeneous) | error |  |
| [`ST2067-203:2023:6.3.5.3/SoundfieldGroupLinkIdNotInTrackFile`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:6.3.5.3/SoundfieldGroupLinkIdNotInTrackFile) | error |  |
| [`ST2067-203:2023:7.2.2/OperationalModeALabelItems`](/imferno/pr-329/reference/requirements/st2067-203#ST2067-203:2023:7.2.2/OperationalModeALabelItems) | error |  |



## SMPTE ST 2067-204 — Audio with ADM Metadata Plug-in

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2067-204:2026-05:6.3.2/SequenceResourceNotTrackFile`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:6.3.2/SequenceResourceNotTrackFile) | error |  |
| [`ST2067-204:2026-05:6.3.4.1/VirtualTrackParameterSetMissing`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:6.3.4.1/VirtualTrackParameterSetMissing) | error |  |
| [`ST2067-204:2026-05:6.3.4.1/VirtualTrackParameterSetDuplicate`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:6.3.4.1/VirtualTrackParameterSetDuplicate) | error |  |
| [`ST2067-204:2026-05:6.3.4.2/VirtualTrackParameterSetIdDuplicate`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:6.3.4.2/VirtualTrackParameterSetIdDuplicate) | error |  |
| [`ST2067-204:2026-05:6.3.4.3/VirtualTrackParameterSetOrphaned`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:6.3.4.3/VirtualTrackParameterSetOrphaned) | error |  |
| [`ST2067-204:2026-05:6.3.4.1/VirtualTrackParameterSetInvalid`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:6.3.4.1/VirtualTrackParameterSetInvalid) | error |  |
| [`ST2067-204:2026-05:6.3.4.4/OperationalModeUnknown`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:6.3.4.4/OperationalModeUnknown) | error |  |
| [`ST2067-204:2026-05:7.1/OperationalModeNotRecognized`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:7.1/OperationalModeNotRecognized) | warning |  |
| [`ST2067-204:2026-05:6.3.4.5/SoundfieldGroupSelectorDuplicate`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:6.3.4.5/SoundfieldGroupSelectorDuplicate) | error |  |
| [`ST2067-204:2026-05:6.3.5.2/SoundfieldGroupSelectorResourceIdOrphaned`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:6.3.5.2/SoundfieldGroupSelectorResourceIdOrphaned) | error |  |
| [`ST2067-204:2026-05:6.3.4.5/SoundfieldGroupLinkIdDuplicate`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:6.3.4.5/SoundfieldGroupLinkIdDuplicate) | error |  |
| [`ST2067-204:2026-05:6.3.3/EditRateNotHomogeneous`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:6.3.3/EditRateNotHomogeneous) | error |  |
| [`ST2067-204:2026-05:5.1/TrackFileNotWAVEPCM`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:5.1/TrackFileNotWAVEPCM) | error |  |
| [`ST2067-204:2026-05:5.1/TrackFileChannelAssignment`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:5.1/TrackFileChannelAssignment) | error |  |
| [`ST2067-204:2026-05:5.4.1/ForbiddenMCASubDescriptor`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:5.4.1/ForbiddenMCASubDescriptor) | error |  |
| [`ST2067-204:2026-05:6.3.2/ResourceEditRateNotTrackFile`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:6.3.2/ResourceEditRateNotTrackFile) | error |  |
| [`ST2067-204:2026-05:6.3.3/AudioSampleRateNotHomogeneous`](/imferno/pr-329/reference/requirements/st2067-204#ST2067-204:2026-05:6.3.3/AudioSampleRateNotHomogeneous) | error |  |



## SMPTE ST 2067-100 — Output Profile List

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2067-100:2014:5.2.9/DuplicateAlias`](/imferno/pr-329/reference/requirements/st2067-100#ST2067-100:2014:5.2.9/DuplicateAlias) | error |  |
| [`ST2067-100:2014:5.2.10/DuplicateMacroName`](/imferno/pr-329/reference/requirements/st2067-100#ST2067-100:2014:5.2.10/DuplicateMacroName) | error |  |
| [`ST2067-100:2014:5.2.11/SignerWithoutSignature`](/imferno/pr-329/reference/requirements/st2067-100#ST2067-100:2014:5.2.11/SignerWithoutSignature) | error |  |
| [`ST2067-100:2014:5.2.12/SignatureWithoutSigner`](/imferno/pr-329/reference/requirements/st2067-100#ST2067-100:2014:5.2.12/SignatureWithoutSigner) | error |  |
| [`ST2067-100:2014:7/MacroOrder`](/imferno/pr-329/reference/requirements/st2067-100#ST2067-100:2014:7/MacroOrder) | error |  |
| [`ST2067-100:2014:8.1/HandleNotRelativePath`](/imferno/pr-329/reference/requirements/st2067-100#ST2067-100:2014:8.1/HandleNotRelativePath) | error |  |
| [`ST2067-100:2014:8.2/HandleUnresolved`](/imferno/pr-329/reference/requirements/st2067-100#ST2067-100:2014:8.2/HandleUnresolved) | error |  |
| [`ST2067-100:2014:B/PresetNotAlone`](/imferno/pr-329/reference/requirements/st2067-100#ST2067-100:2014:B/PresetNotAlone) | error |  |



## SMPTE ST 2067-101 — OPL Common Image Definitions and Macros

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2067-101:2014:7.1/PixelDecoderStructure`](/imferno/pr-329/reference/requirements/st2067-101#ST2067-101:2014:7.1/PixelDecoderStructure) | error |  |
| [`ST2067-101:2018:7.1/PixelDecoderStructure`](/imferno/pr-329/reference/requirements/st2067-101#ST2067-101:2018:7.1/PixelDecoderStructure) | error |  |
| [`ST2067-101:2014:8.1/PixelEncoderStructure`](/imferno/pr-329/reference/requirements/st2067-101#ST2067-101:2014:8.1/PixelEncoderStructure) | error |  |
| [`ST2067-101:2018:8.1/PixelEncoderStructure`](/imferno/pr-329/reference/requirements/st2067-101#ST2067-101:2018:8.1/PixelEncoderStructure) | error |  |
| [`ST2067-101:2014:9.1/ImageCropStructure`](/imferno/pr-329/reference/requirements/st2067-101#ST2067-101:2014:9.1/ImageCropStructure) | error |  |
| [`ST2067-101:2018:9.1/ImageCropStructure`](/imferno/pr-329/reference/requirements/st2067-101#ST2067-101:2018:9.1/ImageCropStructure) | error |  |
| [`ST2067-101:2014:10.1/ImageScaleStructure`](/imferno/pr-329/reference/requirements/st2067-101#ST2067-101:2014:10.1/ImageScaleStructure) | error |  |
| [`ST2067-101:2018:10.1/ImageScaleStructure`](/imferno/pr-329/reference/requirements/st2067-101#ST2067-101:2018:10.1/ImageScaleStructure) | error |  |
| [`ST2067-101:2014:8.1.2.2/ColorEncodingUnknown`](/imferno/pr-329/reference/requirements/st2067-101#ST2067-101:2014:8.1.2.2/ColorEncodingUnknown) | error |  |
| [`ST2067-101:2018:8.1.2.2/ColorEncodingUnknown`](/imferno/pr-329/reference/requirements/st2067-101#ST2067-101:2018:8.1.2.2/ColorEncodingUnknown) | error |  |
| [`ST2067-101:2014:9.2.4.3/FillColorUnknown`](/imferno/pr-329/reference/requirements/st2067-101#ST2067-101:2014:9.2.4.3/FillColorUnknown) | error |  |
| [`ST2067-101:2018:9.2.4.3/FillColorUnknown`](/imferno/pr-329/reference/requirements/st2067-101#ST2067-101:2018:9.2.4.3/FillColorUnknown) | error |  |



## SMPTE ST 2067-102 — Common Image Pixel Color Schemes

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2067-102:2014:4.2/PixelValueOutOfRange`](/imferno/pr-329/reference/requirements/st2067-102#ST2067-102:2014:4.2/PixelValueOutOfRange) | error |  |
| [`ST2067-102:2017:4.2/PixelValueOutOfRange`](/imferno/pr-329/reference/requirements/st2067-102#ST2067-102:2017:4.2/PixelValueOutOfRange) | error |  |
| [`ST2067-102:2022:4.2/PixelValueOutOfRange`](/imferno/pr-329/reference/requirements/st2067-102#ST2067-102:2022:4.2/PixelValueOutOfRange) | error |  |
| [`ST2067-102:2022:10/DeprecatedColorScheme`](/imferno/pr-329/reference/requirements/st2067-102#ST2067-102:2022:10/DeprecatedColorScheme) | warning |  |



## SMPTE ST 2067-103 — OPL Common Audio Definition and Macros

| Code | Severity | Reports |
| --- | --- | --- |
| [`ST2067-103:2014:6.2/AudioRoutingStructure`](/imferno/pr-329/reference/requirements/st2067-103#ST2067-103:2014:6.2/AudioRoutingStructure) | error |  |
| [`ST2067-103:2021:6.2/AudioRoutingStructure`](/imferno/pr-329/reference/requirements/st2067-103#ST2067-103:2021:6.2/AudioRoutingStructure) | error |  |
| [`ST2067-103:2014:6.2.1/DuplicateOutputChannelHandle`](/imferno/pr-329/reference/requirements/st2067-103#ST2067-103:2014:6.2.1/DuplicateOutputChannelHandle) | error |  |
| [`ST2067-103:2021:6.2.1/DuplicateOutputChannelHandle`](/imferno/pr-329/reference/requirements/st2067-103#ST2067-103:2021:6.2.1/DuplicateOutputChannelHandle) | error |  |
| [`ST2067-103:2014:6.3.3/DuplicateInputEntityHandle`](/imferno/pr-329/reference/requirements/st2067-103#ST2067-103:2014:6.3.3/DuplicateInputEntityHandle) | error |  |
| [`ST2067-103:2021:6.3.3/DuplicateInputEntityHandle`](/imferno/pr-329/reference/requirements/st2067-103#ST2067-103:2021:6.3.3/DuplicateInputEntityHandle) | error |  |



## W3C IMSC1 — TTML Profiles for Internet Media Subtitles and Captions

| Code | Severity | Reports |
| --- | --- | --- |
| [`IMSC1:1.0:4/DocumentNotWellFormed`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:4/DocumentNotWellFormed) | error |  |
| [`IMSC1:1.1:7.1/DocumentNotWellFormed`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.1/DocumentNotWellFormed) | error |  |
| [`IMSC1:1.1:7.1/EntityDeclaredOrReferenced`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.1/EntityDeclaredOrReferenced) | warning |  |
| [`IMSC1:1.1:9.4.5.1/ImageNotPng`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.4.5.1/ImageNotPng) | error |  |
| [`IMSC1:1.0:8.3/ImagePixelsNotSquare`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:8.3/ImagePixelsNotSquare) | error |  |
| [`IMSC1:1.1:9.3/ImagePixelsNotSquare`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.3/ImagePixelsNotSquare) | error |  |
| [`IMSC1:1.0:6.7.1/AspectRatioInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.7.1/AspectRatioInvalid) | error |  |
| [`IMSC1:1.1:7.8.1/AspectRatioInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.8.1/AspectRatioInvalid) | error |  |
| [`IMSC1:1.0:6.7.2/ProgressivelyDecodableInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.7.2/ProgressivelyDecodableInvalid) | error |  |
| [`IMSC1:1.1:7.8.2/ProgressivelyDecodableInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.8.2/ProgressivelyDecodableInvalid) | error |  |
| [`IMSC1:1.0:6.7.3/ForcedDisplayInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.7.3/ForcedDisplayInvalid) | error |  |
| [`IMSC1:1.1:7.8.3/ForcedDisplayInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.8.3/ForcedDisplayInvalid) | error |  |
| [`IMSC1:1.1:7.8.5/ActiveAreaInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.8.5/ActiveAreaInvalid) | error |  |
| [`IMSC1:1.1:7.8.6/FillLineGapInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.8.6/FillLineGapInvalid) | error |  |
| [`IMSC1:1.1:7.12.4/AspectRatioWithDisplayAspectRatio`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.12.4/AspectRatioWithDisplayAspectRatio) | error |  |
| [`IMSC1:1.0:6.11/CellUnitsOutsideLinePadding`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.11/CellUnitsOutsideLinePadding) | error |  |
| [`IMSC1:1.1:7.12.8/CellUnitsOutsideLinePadding`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.12.8/CellUnitsOutsideLinePadding) | error |  |
| [`IMSC1:1.0:6.11/CellResolutionMissing`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.11/CellResolutionMissing) | warning |  |
| [`IMSC1:1.0:6.11/NegativeLength`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.11/NegativeLength) | error |  |
| [`IMSC1:1.1:8.4.5/NegativeLength`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:8.4.5/NegativeLength) | error |  |
| [`IMSC1:1.1:9.4.3/ImageProfileNegativeLength`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.4.3/ImageProfileNegativeLength) | error |  |
| [`IMSC1:1.0:7.4/OriginUnits`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:7.4/OriginUnits) | error |  |
| [`IMSC1:1.1:8.4.7/OriginUnits`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:8.4.7/OriginUnits) | error |  |
| [`IMSC1:1.1:8.4.7/OriginWithPosition`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:8.4.7/OriginWithPosition) | error |  |
| [`IMSC1:1.1:8.4.8/PositionUnits`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:8.4.8/PositionUnits) | error |  |
| [`IMSC1:1.1:7.12.9/RootContainerUnitsWrongAxis`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.12.9/RootContainerUnitsWrongAxis) | error |  |
| [`IMSC1:1.1:8.4.11/TextShadowTooMany`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:8.4.11/TextShadowTooMany) | error |  |
| [`IMSC1:1.1:8.4.4/FontFamilyWhiteSpace`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:8.4.4/FontFamilyWhiteSpace) | warning |  |
| [`IMSC1:1.0:7.4/RegionExtent`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:7.4/RegionExtent) | error |  |
| [`IMSC1:1.1:8.4.2/RegionExtent`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:8.4.2/RegionExtent) | error |  |
| [`IMSC1:1.1:8.4.2/RegionExtentFromStyle`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:8.4.2/RegionExtentFromStyle) | warning |  |
| [`IMSC1:1.0:8.4/ImageProfileRegionExtent`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:8.4/ImageProfileRegionExtent) | error |  |
| [`IMSC1:1.1:9.4.2/ImageProfileRegionExtent`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.4.2/ImageProfileRegionExtent) | error |  |
| [`IMSC1:1.0:7.4/TextProfileImage`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:7.4/TextProfileImage) | error |  |
| [`IMSC1:1.1:6/TextProfileImage`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:6/TextProfileImage) | error |  |
| [`IMSC1:1.0:7.4/AnamorphicFontSize`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:7.4/AnamorphicFontSize) | error |  |
| [`IMSC1:1.1:6/AnamorphicFontSize`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:6/AnamorphicFontSize) | error |  |
| [`IMSC1:1.0:7.4/BlurredTextOutline`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:7.4/BlurredTextOutline) | error |  |
| [`IMSC1:1.1:6/BlurredTextOutline`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:6/BlurredTextOutline) | error |  |
| [`IMSC1:1.0:8.4/ImageProfileNestedDiv`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:8.4/ImageProfileNestedDiv) | error |  |
| [`IMSC1:1.1:6/ImageProfileNestedDiv`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:6/ImageProfileNestedDiv) | error |  |
| [`IMSC1:1.0:8.4/BackgroundImageHorizontalVertical`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:8.4/BackgroundImageHorizontalVertical) | error |  |
| [`IMSC1:1.1:9.4.5.2/BackgroundImageHorizontalVertical`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.4.5.2/BackgroundImageHorizontalVertical) | error |  |
| [`IMSC1:1.0:8.4/SmpteImageElement`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:8.4/SmpteImageElement) | error |  |
| [`IMSC1:1.1:9.4.5.3/SmpteImageElement`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.4.5.3/SmpteImageElement) | error |  |
| [`IMSC1:1.0:6.11/MixedTimeExpressions`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.11/MixedTimeExpressions) | warning |  |
| [`IMSC1:1.0:6.11/ContentNotTimed`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.11/ContentNotTimed) | warning |  |
| [`IMSC1:1.1:7.12.13/ContentNotTimed`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.12.13/ContentNotTimed) | warning |  |
| [`IMSC1:1.0:8.4/ImageProfileProhibitedFeature`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:8.4/ImageProfileProhibitedFeature) | error |  |
| [`IMSC1:1.1:6/ImageProfileProhibitedFeature`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:6/ImageProfileProhibitedFeature) | error |  |
| [`IMSC1:1.0:6.9/ProfileSignalling`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.9/ProfileSignalling) | warning |  |
| [`IMSC1:1.1:7.9.1/ProfileSignalling`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.9.1/ProfileSignalling) | warning |  |
| [`IMSC1:1.0:6.9/ProfileSignalBothProfiles`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.9/ProfileSignalBothProfiles) | error |  |
| [`IMSC1:1.0:6.7.4/AltTextInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.7.4/AltTextInvalid) | error |  |
| [`IMSC1:1.1:7.8.4/AltTextInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.8.4/AltTextInvalid) | error |  |
| [`IMSC1:1.1:7.12.2/AltTextWithAltTextItem`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.12.2/AltTextWithAltTextItem) | error |  |
| [`IMSC1:1.0:8.3/BackgroundImageAltTextMissing`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:8.3/BackgroundImageAltTextMissing) | warning |  |
| [`IMSC1:1.1:9.4.5.1/BackgroundImageAltTextMissing`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.4.5.1/BackgroundImageAltTextMissing) | warning |  |
| [`IMSC1:1.1:9.4.4/ImageAltTextMissing`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.4.4/ImageAltTextMissing) | warning |  |
| [`IMSC1:1.1:9.4.4/ImageElementParent`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.4.4/ImageElementParent) | error |  |
| [`IMSC1:1.1:9.4.4/ImageElementMultiple`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.4.4/ImageElementMultiple) | error |  |
| [`IMSC1:1.1:9.4.4/ImageElementMissingSrc`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.4.4/ImageElementMissingSrc) | error |  |
| [`IMSC1:1.1:9.4.4/ImageElementMissingType`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.4.4/ImageElementMissingType) | error |  |
| [`IMSC1:1.1:9.4.5.1/BackgroundImageWithImage`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.4.5.1/BackgroundImageWithImage) | error |  |
| [`IMSC1:1.0:6.7.2/NotProgressivelyDecodable`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.7.2/NotProgressivelyDecodable) | error |  |
| [`IMSC1:1.1:7.8.2/NotProgressivelyDecodable`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.8.2/NotProgressivelyDecodable) | error |  |
| [`IMSC1:1.0:6.8.2/RegionOutsideRootContainer`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.8.2/RegionOutsideRootContainer) | error |  |
| [`IMSC1:1.1:7.12.1.2/RegionOutsideRootContainer`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.12.1.2/RegionOutsideRootContainer) | error |  |
| [`IMSC1:1.0:7.4/LineHeightNormal`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:7.4/LineHeightNormal) | warning |  |
| [`IMSC1:1.0:7.4/ParagraphLineHeight`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:7.4/ParagraphLineHeight) | warning |  |
| [`IMSC1:1.1:8.4.6/ParagraphLineHeight`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:8.4.6/ParagraphLineHeight) | warning |  |
| [`IMSC1:1.0:7.4/TextOutlineTooThick`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:7.4/TextOutlineTooThick) | error |  |
| [`IMSC1:1.1:8.4.10/TextOutlineTooThick`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:8.4.10/TextOutlineTooThick) | error |  |
| [`IMSC1:1.1:8.4.9/RubyAlignValue`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:8.4.9/RubyAlignValue) | error |  |
| [`IMSC1:1.0:8.3/BackgroundImageSize`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:8.3/BackgroundImageSize) | error |  |
| [`IMSC1:1.1:9.4.5.1/BackgroundImageSize`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.4.5.1/BackgroundImageSize) | error |  |
| [`IMSC1:1.1:9.4.4/ImageElementExtent`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.4.4/ImageElementExtent) | error |  |
| [`IMSC1:1.0:6.8.2/PresentedRegionsOverlap`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.8.2/PresentedRegionsOverlap) | error |  |
| [`IMSC1:1.1:7.12.1.2/PresentedRegionsOverlap`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.12.1.2/PresentedRegionsOverlap) | error |  |
| [`IMSC1:1.0:6.8.3/TooManyPresentedRegions`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.8.3/TooManyPresentedRegions) | error |  |
| [`IMSC1:1.1:7.12.1.3/TooManyPresentedRegions`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.12.1.3/TooManyPresentedRegions) | error |  |
| [`IMSC1:1.0:8.2.2/ImageProfileRegionDivs`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:8.2.2/ImageProfileRegionDivs) | error |  |
| [`IMSC1:1.1:9.2.2/ImageProfileRegionDivs`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:9.2.2/ImageProfileRegionDivs) | error |  |
| [`IMSC1:1.0:6.10/RenderModelExceeded`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.10/RenderModelExceeded) | error |  |
| [`IMSC1:1.1:7.10/RenderModelExceeded`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.10/RenderModelExceeded) | error |  |
| [`IMSC1:1.0:6.10/RenderModelLaterStart`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:6.10/RenderModelLaterStart) | warning |  |
| [`IMSC1:1.1:7.10/RenderModelLaterStart`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:7.10/RenderModelLaterStart) | warning |  |
| [`IMSC1:1.0:4/TtmlNamespaceError`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:4/TtmlNamespaceError) | error |  |
| [`IMSC1:1.1:4/TtmlNamespaceError`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:4/TtmlNamespaceError) | error |  |
| [`IMSC1:1.0:4/TtmlAttributeNotAllowed`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:4/TtmlAttributeNotAllowed) | warning |  |
| [`IMSC1:1.0:4/TtmlContentModelViolation`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:4/TtmlContentModelViolation) | error |  |
| [`IMSC1:1.1:4/TtmlContentModelViolation`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:4/TtmlContentModelViolation) | error |  |
| [`IMSC1:1.0:4/TtmlAttributeMissing`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:4/TtmlAttributeMissing) | error |  |
| [`IMSC1:1.1:4/TtmlAttributeMissing`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:4/TtmlAttributeMissing) | error |  |
| [`IMSC1:1.0:4/TtmlAttributeValueInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:4/TtmlAttributeValueInvalid) | error |  |
| [`IMSC1:1.1:4/TtmlAttributeValueInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:4/TtmlAttributeValueInvalid) | error |  |
| [`IMSC1:1.0:4/TtmlIdInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:4/TtmlIdInvalid) | error |  |
| [`IMSC1:1.1:4/TtmlIdInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:4/TtmlIdInvalid) | error |  |
| [`IMSC1:1.0:4/TtmlReferenceInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.0:4/TtmlReferenceInvalid) | error |  |
| [`IMSC1:1.1:4/TtmlReferenceInvalid`](/imferno/pr-329/reference/requirements/w3c-imsc1#IMSC1:1.1:4/TtmlReferenceInvalid) | error |  |



## XML Schema validation

| Code | Severity | Reports |
| --- | --- | --- |
| [`XSD:CPL-2013:5.1/ElementMissing`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2013:5.1/ElementMissing) | error |  |
| [`XSD:CPL-2016:5.1/ElementMissing`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2016:5.1/ElementMissing) | error |  |
| [`XSD:CPL-2020:5.1/ElementMissing`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2020:5.1/ElementMissing) | error |  |
| [`XSD:PKL-2016:K/ElementMissing`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:PKL-2016:K/ElementMissing) | error |  |
| [`XSD:DCI-PKL-2007:7/ElementMissing`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:DCI-PKL-2007:7/ElementMissing) | error |  |
| [`XSD:SCM-2018:6.2/ElementMissing`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:SCM-2018:6.2/ElementMissing) | error |  |
| [`XSD:OPL-2014:4.2/ElementMissing`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:OPL-2014:4.2/ElementMissing) | error |  |
| [`XSD:AM-2014:11/ElementMissing`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:AM-2014:11/ElementMissing) | error |  |
| [`XSD:custom/ElementMissing`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:custom/ElementMissing) | error |  |
| [`XSD:CPL-2013:5.1/UnexpectedElement`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2013:5.1/UnexpectedElement) | error |  |
| [`XSD:CPL-2016:5.1/UnexpectedElement`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2016:5.1/UnexpectedElement) | error |  |
| [`XSD:CPL-2020:5.1/UnexpectedElement`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2020:5.1/UnexpectedElement) | error |  |
| [`XSD:PKL-2016:K/UnexpectedElement`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:PKL-2016:K/UnexpectedElement) | error |  |
| [`XSD:DCI-PKL-2007:7/UnexpectedElement`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:DCI-PKL-2007:7/UnexpectedElement) | error |  |
| [`XSD:SCM-2018:6.2/UnexpectedElement`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:SCM-2018:6.2/UnexpectedElement) | error |  |
| [`XSD:OPL-2014:4.2/UnexpectedElement`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:OPL-2014:4.2/UnexpectedElement) | error |  |
| [`XSD:AM-2014:11/UnexpectedElement`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:AM-2014:11/UnexpectedElement) | error |  |
| [`XSD:custom/UnexpectedElement`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:custom/UnexpectedElement) | error |  |
| [`XSD:CPL-2013:5.1/PatternInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2013:5.1/PatternInvalid) | error |  |
| [`XSD:CPL-2016:5.1/PatternInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2016:5.1/PatternInvalid) | error |  |
| [`XSD:CPL-2020:5.1/PatternInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2020:5.1/PatternInvalid) | error |  |
| [`XSD:PKL-2016:K/PatternInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:PKL-2016:K/PatternInvalid) | error |  |
| [`XSD:DCI-PKL-2007:7/PatternInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:DCI-PKL-2007:7/PatternInvalid) | error |  |
| [`XSD:SCM-2018:6.2/PatternInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:SCM-2018:6.2/PatternInvalid) | error |  |
| [`XSD:OPL-2014:4.2/PatternInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:OPL-2014:4.2/PatternInvalid) | error |  |
| [`XSD:AM-2014:11/PatternInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:AM-2014:11/PatternInvalid) | error |  |
| [`XSD:custom/PatternInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:custom/PatternInvalid) | error |  |
| [`XSD:CPL-2013:5.1/TypeInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2013:5.1/TypeInvalid) | error |  |
| [`XSD:CPL-2016:5.1/TypeInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2016:5.1/TypeInvalid) | error |  |
| [`XSD:CPL-2020:5.1/TypeInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2020:5.1/TypeInvalid) | error |  |
| [`XSD:PKL-2016:K/TypeInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:PKL-2016:K/TypeInvalid) | error |  |
| [`XSD:DCI-PKL-2007:7/TypeInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:DCI-PKL-2007:7/TypeInvalid) | error |  |
| [`XSD:SCM-2018:6.2/TypeInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:SCM-2018:6.2/TypeInvalid) | error |  |
| [`XSD:OPL-2014:4.2/TypeInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:OPL-2014:4.2/TypeInvalid) | error |  |
| [`XSD:AM-2014:11/TypeInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:AM-2014:11/TypeInvalid) | error |  |
| [`XSD:custom/TypeInvalid`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:custom/TypeInvalid) | error |  |
| [`XSD:CPL-2013:5.1/SchemaConstraintFailed`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2013:5.1/SchemaConstraintFailed) | error |  |
| [`XSD:CPL-2016:5.1/SchemaConstraintFailed`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2016:5.1/SchemaConstraintFailed) | error |  |
| [`XSD:CPL-2020:5.1/SchemaConstraintFailed`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2020:5.1/SchemaConstraintFailed) | error |  |
| [`XSD:PKL-2016:K/SchemaConstraintFailed`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:PKL-2016:K/SchemaConstraintFailed) | error |  |
| [`XSD:DCI-PKL-2007:7/SchemaConstraintFailed`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:DCI-PKL-2007:7/SchemaConstraintFailed) | error |  |
| [`XSD:SCM-2018:6.2/SchemaConstraintFailed`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:SCM-2018:6.2/SchemaConstraintFailed) | error |  |
| [`XSD:OPL-2014:4.2/SchemaConstraintFailed`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:OPL-2014:4.2/SchemaConstraintFailed) | error |  |
| [`XSD:AM-2014:11/SchemaConstraintFailed`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:AM-2014:11/SchemaConstraintFailed) | error |  |
| [`XSD:custom/SchemaConstraintFailed`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:custom/SchemaConstraintFailed) | error |  |
| [`XSD:CPL-2013:5.1/ValidationAborted`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2013:5.1/ValidationAborted) | critical |  |
| [`XSD:CPL-2016:5.1/ValidationAborted`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2016:5.1/ValidationAborted) | critical |  |
| [`XSD:CPL-2020:5.1/ValidationAborted`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:CPL-2020:5.1/ValidationAborted) | critical |  |
| [`XSD:PKL-2016:K/ValidationAborted`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:PKL-2016:K/ValidationAborted) | critical |  |
| [`XSD:DCI-PKL-2007:7/ValidationAborted`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:DCI-PKL-2007:7/ValidationAborted) | critical |  |
| [`XSD:SCM-2018:6.2/ValidationAborted`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:SCM-2018:6.2/ValidationAborted) | critical |  |
| [`XSD:OPL-2014:4.2/ValidationAborted`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:OPL-2014:4.2/ValidationAborted) | critical |  |
| [`XSD:AM-2014:11/ValidationAborted`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:AM-2014:11/ValidationAborted) | critical |  |
| [`XSD:custom/ValidationAborted`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:custom/ValidationAborted) | critical |  |
| [`XSD:NoSchema/NotValidated`](/imferno/pr-329/reference/requirements/imferno-checks#XSD:NoSchema/NotValidated) | info |  |



## imferno engine

| Code | Severity | Reports |
| --- | --- | --- |
| [`IMFERNO:Package/MultiVolumePackage`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/MultiVolumePackage) | info |  |
| [`IMFERNO:Package/VolumesNotGiven`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/VolumesNotGiven) | info |  |
| [`IMFERNO:Package/VolumeSetInconsistent`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/VolumeSetInconsistent) | warning |  |
| [`IMFERNO:Package/ChunksNotJoined`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/ChunksNotJoined) | warning |  |
| [`IMFERNO:Cpl/ExtensionSequenceNotValidated`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Cpl/ExtensionSequenceNotValidated) | warning |  |
| [`IMFERNO:Cpl/MarkerLabelScopeNotValidated`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Cpl/MarkerLabelScopeNotValidated) | warning |  |
| [`IMFERNO:Package/OplNotFullyValidated`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/OplNotFullyValidated) | warning |  |
| [`IMFERNO:Cpl/SequenceListUnreadable`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Cpl/SequenceListUnreadable) | warning |  |
| [`IMFERNO:Mxf/TrackFileIdentityNotValidated`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/TrackFileIdentityNotValidated) | warning |  |
| [`IMFERNO:Package/SupplementalTrackFilesNotValidated`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/SupplementalTrackFilesNotValidated) | info |  |
| [`IMFERNO:Package/EditionAssumed`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/EditionAssumed) | info |  |
| [`IMFERNO:Package/EditionConflict`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/EditionConflict) | warning |  |
| [`IMFERNO:Package/EditionPinned`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/EditionPinned) | info |  |
| [`IMFERNO:Package/PinNotApplied`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/PinNotApplied) | warning |  |
| [`IMFERNO:Package/DeliveryNotChecked`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/DeliveryNotChecked) | info |  |
| [`IMFERNO:Package/DiskChecksNotRun`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/DiskChecksNotRun) | info |  |
| [`IMFERNO:Package/PackageChecksNotRun`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/PackageChecksNotRun) | info |  |
| [`IMFERNO:Package/DocumentTypeMismatch`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/DocumentTypeMismatch) | error |  |
| [`IMFERNO:Mxf/EssenceChecksNotRun`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/EssenceChecksNotRun) | info |  |
| [`IMFERNO:Mxf/OpenFailed`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/OpenFailed) | critical |  |
| [`IMFERNO:Mxf/PartitionPackParseFailed`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/PartitionPackParseFailed) | critical |  |
| [`IMFERNO:Mxf/RegXmlConversionFailed`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/RegXmlConversionFailed) | warning |  |
| [`IMFERNO:Mxf/MxfHeaderUnreadable`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/MxfHeaderUnreadable) | warning |  |
| [`IMFERNO:Mxf/MxfFooterNotLocated`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/MxfFooterNotLocated) | warning |  |
| [`IMFERNO:Mxf/EssenceContainerNotRecognised`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/EssenceContainerNotRecognised) | warning |  |
| [`IMFERNO:Mxf/EncryptionNotFullyValidated`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/EncryptionNotFullyValidated) | warning |  |
| [`IMFERNO:Package/EncryptedEssenceNotChecked`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/EncryptedEssenceNotChecked) | info |  |
| [`IMFERNO:Mxf/CodestreamNotChecked`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/CodestreamNotChecked) | info |  |
| [`IMFERNO:Mxf/IabFramesNotChecked`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/IabFramesNotChecked) | info |  |
| [`IMFERNO:Mxf/TimedTextTimingNotChecked`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/TimedTextTimingNotChecked) | info |  |
| [`IMFERNO:Mxf/TimedTextDocumentNotChecked`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/TimedTextDocumentNotChecked) | info |  |
| [`IMFERNO:Mxf/TimedTextImageNotRead`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/TimedTextImageNotRead) | info |  |
| [`IMFERNO:Mxf/TimedTextImageMissing`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/TimedTextImageMissing) | warning |  |
| [`IMFERNO:Mxf/TimedTextImscVersionAssumed`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/TimedTextImscVersionAssumed) | info |  |
| [`IMFERNO:Mxf/EssenceContainersDetected`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Mxf/EssenceContainersDetected) | info |  |
| [`IMFERNO:General/IoError`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:General/IoError) | error |  |
| [`IMFERNO:Package/UnreferencedAsset`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/UnreferencedAsset) | info |  |
| [`IMFERNO:Package/UnlistedEssence`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/UnlistedEssence) | info |  |
| [`IMFERNO:Package/ParseError`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/ParseError) | critical |  |
| [`IMFERNO:Package/PklParseError`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/PklParseError) | error |  |
| [`IMFERNO:Package/XmlAssetParseError`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/XmlAssetParseError) | warning |  |
| [`IMFERNO:Package/CplUnparseable`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/CplUnparseable) | warning |  |
| [`IMFERNO:Package/XmlReadError`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/XmlReadError) | warning |  |
| [`IMFERNO:Package/ReadDirError`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/ReadDirError) | info |  |
| [`IMFERNO:Package/DirEntryError`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/DirEntryError) | info |  |
| [`IMFERNO:Package/PathTraversal`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/PathTraversal) | error |  |
| [`IMFERNO:Package/ApplicationProfileNotValidated`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/ApplicationProfileNotValidated) | warning |  |
| [`IMFERNO:Cpl/ApplicationNotFullyValidated`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Cpl/ApplicationNotFullyValidated) | warning |  |
| [`IMFERNO:Package/SignatureNotValidated`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Package/SignatureNotValidated) | warning |  |
| [`IMFERNO:Engine/RuleNotInEdition`](/imferno/pr-329/reference/requirements/imferno-checks#IMFERNO:Engine/RuleNotInEdition) | warning |  |

