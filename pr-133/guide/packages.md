> For AI agents: the complete documentation index is available at /imferno/pr-133/llms.txt, the full documentation bundle is available at /imferno/pr-133/llms-full.txt.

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

A title can have multiple CPLs sharing the same essence. A supplemental CPL adds a new version (say, a Dutch dub) without duplicating the video MXF — it just points to the same file UUID.

imferno tracks supplemental relationships via the `isSupplemental` flag on `CplReport`.

## Applications

A CPL names the Application it conforms to in its `ApplicationIdentification` element, and imferno selects the Application's rules from it. imferno validates:

| Application           | Standard   | Editions                     |
| --------------------- | ---------- | ---------------------------- |
| Application #2        | ST 2067-20 | 2013, 2016                   |
| Application #2E       | ST 2067-21 | 2014, 2016, 2020, 2023, 2026 |
| Application #5 (ACES) | ST 2067-50 | 2018 (in part)               |

Application #2 uses JPEG 2000 images up to HD (1920 pixels wide). Application #2E extends it to larger images (up to 4096 pixels wide) and more colorimetries, including, from the 2016 edition, high dynamic range (ST 2084). Application #5 carries ACES images (ST 2065-4) for archiving. imferno checks what the CPL shows of it: the ApplicationIdentification, the image descriptor items ST 2065-5 sets, the ACES Picture and Target Frame sub-descriptors, constant image characteristics and Segment durations. It does not read the ACES images or Target Frames inside the track files, so an Application #5 package is always reported as not fully validated. Other Applications, such as Application #3 (ST 2067-30) and Application #4 (ST 2067-40), are not validated: their CPLs are checked against the core constraints only, and the report says so. See [Standards Coverage](/imferno/pr-133/reference/standards.md).
