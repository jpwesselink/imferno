> For AI agents: the complete documentation index is available at /imferno/pr-255/llms.txt, the full documentation bundle is available at /imferno/pr-255/llms-full.txt.

# IMF Packages

An IMF Package (IMP) is a directory. Everything in it is described by the ASSETMAP.

```
my-title.imp/
├── ASSETMAP.xml
├── PKL_<uuid>.xml
├── CPL_<uuid>.xml        # one or more
└── <uuid>.mxf            # track files (video, audio, subs, etc.)
```

## ASSETMAP

The entry point, defined by ST 429-9. Lists every asset in the package with its UUID and relative path. imferno reads this first to build the file index.

```xml
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
  <Id>urn:uuid:...</Id>
  <AssetList>
    <Asset>
      <Id>urn:uuid:...</Id>
      <ChunkList>
        <Chunk>
          <Path>CPL_abc123.xml</Path>
        </Chunk>
      </ChunkList>
    </Asset>
    ...
  </AssetList>
</AssetMap>
```

## PKL — Packing List

Lists every asset of the package with its hash, size and type. Used for integrity verification. ST 2067-2:2013 uses the ST 429-8 Packing List; the 2016 and 2020 editions define their own (Annex K in 2016, Annex J in 2020). A package can have more than one Packing List.

## CPL — Composition Playlist

The timeline. A CPL describes one version of the title — a specific language, territory, or rating cut. It references track files by UUID and defines how they are assembled into segments and sequences.

### Segments and sequences

A CPL contains one or more **segments** (acts or reels). Each segment contains **sequences** — parallel tracks:

- `MainImageSequence` — video
- `MainAudioSequence` — audio channels
- `SubtitlesSequence` — subtitles
- `ForcedNarrativeSequence` — forced narrative timed text
- `HearingImpairedCaptionsSequence` — captions
- `IABSequence` — Immersive Audio Bitstream (ST 2067-201)

Each sequence contains **resources** — references to ranges within MXF track files, with entry point, source duration, and edit rate.

## Supplemental packages

A title can have multiple CPLs sharing the same essence. A supplemental package (a _version file_) adds a new version, say a Dutch dub, without repeating the video: its CPL points to the video track file of the original package (the _original version_) by its UUID. ST 2067-2 allows this: an IMP need not contain complete compositions. The 2013 edition defines it as a Partial IMP (§7.6) and says that a Packing List may reference assets which are referenced by other Packing Lists (§7.1). The 2016 edition defines a Partial IMP in §7.2.3; the 2020 edition has no Partial IMP definition. Both say in their informative overview (§7.1, Overview (Informative)) that an IMP can contain any combination of assets and that an asset can be present in several IMPs.

Validated on its own, such a package is not wrong, but imferno cannot check what depends on the track files it does not contain. Each one is reported as `ST2067-2/TrackFileNotInPackage` (info), and each CPL that uses them gets one `IMFERNO:Package/SupplementalTrackFilesNotValidated` notice naming them: the report is then not fully validated (`isFullyValidated: false` in JavaScript, `is_fully_validated` in the CLI's JSON; exit 4 with `--require-full-validation`).

Validate it together with the original package to check them:

```bash
imferno validate ./dutch-vf --with ./original-ov
```

`--with` is repeatable. In the APIs: `ValidationOptions::dependencies` (Rust), the `with` option (Node: package directories or file maps; WASM: file maps, as `validatePackage` takes them). Each CPL TrackFileId is then looked up in this package first (its file is here when both its Packing List and its Asset Map list it), then in each `--with` package in the order given: the first package whose Packing List lists the track file is used. A track file this package's Packing List lists without its Asset Map has no file here, so it is read from a `--with` package too; without one, it is named in the not-validated notice (2016 and 2020 also report it as `UnresolvedUuid`). A track file only in a given package's Asset Map, this package's included, and not in its Packing List, is not part of that package: it is named in the not-validated notice. With them, imferno checks:

| What                                                                                                                                                                                                                           | Rule                                                                                                                                                                                                                                                                                                      | Clause                                      |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------- |
| A track file that is in none of the packages                                                                                                                                                                                   | `TrackFileNotInPackage` (info) and the not-validated notice                                                                                                                                                                                                                                               | ST 2067-2:2013 §7.6, 2016 §7.2.3, 2020 §7.2 |
| Two Packing Lists that give the same asset Id another size, or another hash for the same algorithm: this package's and one of a package it depends on, or two of the packages it depends on for a track file this package uses | `PackingListsDisagreeOnAsset`: error for 2013 (§7.2, the Id shall uniquely identify the asset, with ST 429-8 §6.3, the Hash is the digest of the asset); warning for 2016 and 2020, where only uniqueness within one Packing List is required (§7.3.1) and agreement across Packing Lists is an inference | ST 2067-2:2013 §7.2, 2016/2020 §7.3.1       |
| The CPL TrackFileId against the Top-level File Package UID of the original's track file                                                                                                                                        | `TrackFileIdPackageUidMismatch` (error)                                                                                                                                                                                                                                                                   | ST 2067-2 §6.5                              |
| The CPL's EssenceDescriptor against the File Descriptor of the original's track file                                                                                                                                           | `EssenceDescriptorDiffersFromTrackFile` (error), with the other ST 2067-2 §6.3 checks of the core Resources against their track files                                                                                                                                                                     | ST 2067-2 §6.8                              |
| Audio across the Composition's track files, the original's included                                                                                                                                                            | the ST 2067-2 §6.2.1 / §6.3.2 audio rules                                                                                                                                                                                                                                                                 | ST 2067-2                                   |

The original's track files are read from its folder (MXF header metadata, and the document of a timed text track file for its duration check; not hashed); a track file that cannot be read there, or that is read by random access past its read limits, is named in the not-validated notice. Findings about the original package itself (its own Packing List, its files' structure and hashes) are not reported: validate it on its own. A track file present in several packages is allowed (ST 2067-2:2013 §7.1; the informative §7.1 of 2016/2020: an asset can be in several IMPs). When their Packing Lists disagree on it, imferno cannot tell which one is wrong, and says so.

To tell a supplemental package from the report: each track file that is in none of the packages is a `TrackFileNotInPackage` finding (its `trackFileId` in the context; `track_file_id` in the CLI's JSON), and the `SupplementalTrackFilesNotValidated` notice of each CPL that uses them names them all. A package with neither uses only its own track files, or ones found in the packages given with `--with`.

## Applications

A CPL names the Application it conforms to in its `ApplicationIdentification` element, and imferno selects the Application's rules from it. imferno validates:

| Application           | Standard   | Editions                     |
| --------------------- | ---------- | ---------------------------- |
| Application #2        | ST 2067-20 | 2013, 2016                   |
| Application #2E       | ST 2067-21 | 2014, 2016, 2020, 2023, 2026 |
| Application #5 (ACES) | ST 2067-50 | 2018 (in part)               |

Application #2 uses JPEG 2000 images up to HD (1920 pixels wide). Application #2E extends it to larger images (up to 3840 pixels wide in the 2014 edition, 4096 from 2016 to 2023, 8192 in 2026) and more colorimetries, including, from the 2016 edition, high dynamic range (ST 2084). ST 2067-21:2014 and 2016 apply ST 2067-20 except where they say otherwise, so the coverage of those editions includes the ST 2067-20 edition they apply. Application #5 carries ACES images (ST 2065-4) for archiving. imferno checks what the CPL shows of it: the ApplicationIdentification, the image descriptor items ST 2065-5 sets, the ACES Picture and Target Frame sub-descriptors, constant image characteristics and Segment durations. It does not read the ACES images or Target Frames inside the track files, so an Application #5 package is always reported as not fully validated. Other Applications, such as Application #3 (ST 2067-30) and Application #4 (ST 2067-40), are not validated: their CPLs are checked against the core constraints only, and the report says so. [Standards](/imferno/pr-255/reference/standards.md) gives the coverage of each Application per edition.
