---
title: Standards Coverage
description: Which SMPTE ST-2067 standards imferno implements and to what degree.
---

| Standard | Title | Editions | Coverage |
|---|---|---|---|
| ST 429-9 | Volume Index / Asset Map | 2014 | Complete |
| ST 2067-2 | Core Constraints and Packing List | 2013 / 2016 / 2020 | Complete |
| ST 2067-3 | Composition Playlist | 2013 / 2016 / 2020 | Complete |
| ST 2067-20 | Application #2 (HD) | 2013 / 2016 | Partial — **CPL level checked:** ApplicationIdentification (§7.1), image characteristics of Table 2 (§5.1.2), the image descriptor items of Tables 7, 9, 11 and 13 with Frame Layout (§6.1.2.1.4), Transfer Characteristic, Coding Equations and Color Primaries (§6.1.2.1.5–7), JPEG 2000 coding (§6.1.2, §6.1.2.1.8), Component Max/Min Ref (Table 10), Black/White Ref Level and Color Range (Table 12), J2CLayout (§6.1.2.4.2, 2016), homogeneous image essence (§7.2.1) and segment duration (§7.4). App #2E 2014 and 2016 CPLs get the ST 2067-20:2013 / :2016 rules their §4.1 incorporates, except Table 2, Table 14 and the rules the App #2E edition restates. **Not checked:** the Image Track Files themselves (ST 422 wrapping, JPEG 2000 codestream profile, level and component order), stereoscopy, and the 2013 J2CLayout value (its §6.1.2.4.2 names the PixelLayout item). |
| ST 2067-21 | Application #2E (UHD/HDR) | 2020 / 2023 / 2025 | Complete |
| ST 2067-201 | IAB Level 0 Plug-in | 2019 / 2021 / 2026 | Complete (2026 adds Annex E `IABChannelSubDescriptor` recommendation) |
| ST 377-1 | MXF File Format | 2011 | Complete — KLV traversal, partition packs (header + footer with fallback), full header metadata via RegXML (Preface → MaterialPackage → EssenceDescriptors → sub-descriptors) using the SMPTE Elements/Groups/Types dictionaries, essence container UL detection. (Decoding essence samples into codec output is out of scope for ST 377-1 itself — see the codec rows below.) |
| ST 377-4 | MXF MCA (Multi-Channel Audio) Labeling | 2012 | Complete — MCALinkID, SoundfieldGroupLinkID, MCAChannelID coverage per §6.3–§6.4; ADM/S-ADM audio correctly bypasses the plain-MCA rules per ST 2067-204 §5.4.1. |
| ST 2067-9 | Sidecar Composition Map | 2018 | Complete |
| ST 429-8 | D-Cinema Packing List | 2007 | Not implemented |
| ST 2067-100 | Output Profile List | 2014 | Not implemented |
| ST 2067-202 | ISXD Plug-in | 2022 | Complete |
| ST 2067-203 | MGA S-ADM Audio Plug-in | 2023 | Partial — **CPL level (Clause 6, §7.1, §7.2.3) checked:** `MGASADMSignalSequence` Resources of TrackFileResourceType (§6.3.2), Edit Rate an integer multiple of the Main Image Virtual Track's (§6.3.2) and constant within the Virtual Track (§6.3.3), exactly one `MGASADMVirtualTrackParameterSet` per Virtual Track with a unique Id and a TrackId that names one (§6.3.4.1–§6.3.4.3, Table 6 structure), `MGASADMOperationalMode` a defined Operational Mode (§6.3.4.4, §7), soundfield group selectors (one per Resource, ResourceId of a Resource of the track, no MGASoundfieldGroupLinkID twice; §6.3.4.5, §6.3.5). **Track File level (MXF header metadata) checked:** the referenced file is MGA audio (§5.1); MGA Sound Essence Descriptor AudioSampleRate 48/96 kHz, QuantizationBits 24, SoundCompression uncompressed MGA (§5.5.1 with ST 2127-10 §6), Reference Audio Alignment Level / Reference Image Edit Rate present (should); clip-wrapped (§5.4); ContainerConstraintsSubDescriptor present (§5.1 via ST 2127-1 §4.2 and ST 379-2 §7); exactly one S-ADM metadata section, with identifier 0x02 and index 1, and no Audio Metadata Packs (§4.2, read from the MGA Audio Metadata SubDescriptors); one S-ADM Audio Metadata SubDescriptor per S-ADM payload, linked to its section (ST 2127-10 §8), with SADMProfileLevelULBatch (should, §5.5.2); no AudioChannel / SoundfieldGroup / GroupOfSoundfieldGroups labels and no labels for supplemental sections (§5.6.1); MGA Soundfield Group Label values (MGA Soundfield UL with 'MGASf' / 'MGA Soundfield', or an ST 377-42 label with the 'sg' prefix), MCATagName present, no MCAChannelID, MCAContent / MCAUseClass / MCATitle / MCATitleVersion present (should) (§5.6.2); with the CPL: Resource EditRate equal to the Essence Track's (§6.3.2), constant audio sampling rate (§6.3.3), each MGASoundfieldGroupLinkID an MCALinkID of the Track File (§6.3.5.3), Operational Mode A label items (§7.2.2 Table 8), and the CPL EssenceDescriptor matching the file's descriptor (ST 2067-2 §6.8). **Not checked:** the S-ADM metadata (ITU-R BS.2076 / BS.2125: frame types, one label per soundfield group / audioProgramme, RFC5646SpokenLanguage, ADMAudioProgrammeID and MCATitle values), what only the essence shows (§4.3, the §5.2 index table, ChannelCount against the essence), and MCAContent / MCAUseClass values against the ST 377-41 vocabulary (not required by ST 2067-203:2023). A CPL with an `MGASADMSignalSequence` is therefore reported as not fully validated (`ExtensionSequenceNotValidated`, which names what was not checked). |
| ST 2067-204 | Audio with ADM Metadata Plug-in | 2026-05 | Partial — the only published edition is ST 2067-204:2026-05 (there is no 2023 edition). **CPL level (Clause 6, §7.1, §7.2.3) checked:** the ST 2067-203 rules above with `ADMAudioSequence`, `ADMAudioVirtualTrackParameterSet`, `ADMOperationalMode` and `ADMSoundfieldGroupSelector`, except the integer-multiple Edit Rate rule, which ST 2067-204 does not have (§6.3.2 NOTE). ADM audio is detected via the ST 2131 `ChannelAssignment` label (bytes 9–13 = `04.02.02.10.05`) or `ADM*SubDescriptor` elements; the §5.4.1 prohibition on plain MCA sub-descriptors is respected. **Track File level (MXF header metadata) checked:** the referenced file has a Wave Audio Essence Descriptor whose Channel Assignment is the ST 2131 AudioLabelingFrameworkADMContent label (§5.1), no AudioChannel / SoundfieldGroup / GroupOfSoundfieldGroups labels (§5.4.1), Resource EditRate equal to the Essence Track's (§6.3.2), constant audio sampling rate (§6.3.3). **Not checked:** the ST 2131 SubDescriptors (ADMAudioMetadataSubDescriptor, ADMSoundfieldGroupLabelSubDescriptor and their §5.3 / §5.4.2 / §7.2.2 constraints, ADMSoundfieldGroupLinkID against their MCALinkIDs): the SMPTE registers imferno embeds do not define these sets yet; and the ADM metadata (ITU-R BS.2076). An `ADMAudioSequence` is therefore reported as not fully validated. |
| ST 377-41 | MXF MGA / S-ADM Virtual Tracks | — | Not implemented |
| ST 379-2 | MXF Generic Container | 2010 | Not implemented |
| ST 422 | JPEG 2000 in MXF | 2014 | Not implemented |

Standards not listed are not implemented and not on the roadmap. The "Not implemented" entries above are the recognised gaps relative to the broader IMF ecosystem.

## Known gaps

- Essence samples inside MXF body partitions are not decoded — that's the domain of the codec-specific specs (**ST 422** JPEG 2000 in MXF, **ST 382** AES-3 audio in MXF, **ST 379-2** Generic Container), all listed as "Not implemented" above. ST 377-1 structural validation (KLV, partitions, metadata) is complete; a JPEG 2000 or PCM byte-level decoder is a separate concern
- Multi-volume packages (volumeIndex > 1) parse but are not fully validated
- Output Profile List (OPL) transformation is not implemented
- ST 2067-203 / ST 2067-204 are checked at CPL level and on the MXF header metadata of their Track Files; their audio metadata (ITU-R BS.2076 / BS.2125) and, for ST 2067-204, the ST 2131 SubDescriptors are not validated yet (issue #117)

## Test corpus

Tests run against a vendored IMF corpus covering: App2, App2E 2020/2021, App5 (IMAX), IAB, ISXD, HT (JPEG 2000 High Throughput), MERIDIAN.

The essence-layer ST 2067-203 (S-ADM) and ST 2067-204 (ADM) rules are
additionally validated against the Fraunhofer SMPTE working-group test
corpus (10 MXFs, CC-BY-NC-ND 4.0, not vendored). Fetch it with
`scripts/fetch-fraunhofer-corpus.sh` and drive the essence checks with
`cargo run --example fraunhofer_corpus_check -- test-data/Fraunhofer-SMPTE-ST2067-203-204`.
