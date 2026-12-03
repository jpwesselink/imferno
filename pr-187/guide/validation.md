> For AI agents: the complete documentation index is available at /imferno/pr-187/llms.txt, the full documentation bundle is available at /imferno/pr-187/llms-full.txt.

# Validation

Validation returns a `ValidationReport` — a structured result with issues sorted into four severity buckets: `critical`, `error`, `warning`, and `info`.

## What gets checked

**Package structure** — the Asset Map, Volume Index and Packing Lists (ST 429-9, ST 429-8, ST 2067-2): every asset present, sizes as declared, UUIDs that resolve and are unique, Basic Map Profile v2 paths.

**Documents** — CPLs, OPLs and Sidecar Composition Maps against their XML schemas; CPLs against ST 2067-3 and the ST 2067-2 Core Constraints; OPLs against ST 2067-100 and the image and audio macros of ST 2067-101, ST 2067-102 and ST 2067-103 (macro names, aliases and Handles, macro order, the parameters of each macro, Handles into the CPL's virtual tracks). Macros of other specifications, and whether the macros fit the essence they are applied to, are not checked: such an OPL is reported as not fully validated (`IMFERNO:Package/OplNotFullyValidated`).

**MXF track files** — the header metadata of each track file (ST 377-1, ST 377-4, ST 2067-2, ST 2067-5): partitions, operational pattern, essence descriptors and audio labels, and whether they match the CPL. Essence is not decoded.

**Applications and plug-ins** — Application #2 (ST 2067-20), Application #2E (ST 2067-21), Application #5 ACES (ST 2067-50 with ST 2065-5, on the CPL and header metadata only), IAB (ST 2067-201), ISXD (ST 2067-202), and in part the S-ADM (ST 2067-203) and ADM (ST 2067-204) audio plug-ins. How much of each standard is checked, per edition, is on [Standards](/imferno/pr-187/reference/standards.md).

**Signatures** — the XML signatures of Packing Lists, CPLs and Sidecar Composition Maps are verified (the digest of the document, the RSA signature value, the Signer, the certificate chain in KeyInfo), and the signer's certificates are checked against the ST 430-2 certificate profile. A verified signature shows that the document has not changed since it was signed and that its certificates are consistent with each other. It does not show that the signer is trusted: whether the root certificate is one you trust, and whether a certificate was revoked, cannot be seen in the files and are not checked.

**Hash validation** — SHA-1/SHA-256 against PKL declarations (on by default for a package on local disk in the CLI, the Rust API and `@imferno/node`'s `validatePath` / `validateUri`; opt out with `--skip-hashes` / `skip_hashes` / `skipHashes`, or skip every disk read with `--skip-disk-checks` / `skip_disk_checks` / `skipDiskChecks`).

Presence, size, hash and MXF header checks need the package's files on local disk. For S3 input (`s3://`) only the XML is read, and for in-memory XML (the Rust API with plain file names) there are no files: the checks do not run, and the report says so with an `IMFERNO:Package/DiskChecksNotRun` info notice, unless the disk checks were turned off on request. The in-memory JS entry points (`validate` / `buildReport` in `@imferno/node` and `@imferno/wasm`) have no disk by definition: their disk checks are always off and they report no notice.

What each standard's checks cover, and what they do not, is listed in [Standards](/imferno/pr-187/reference/standards.md).

## Untrusted packages

A package is untrusted input. imferno reads only what the Asset Map maps inside the package root (the directory of `ASSETMAP.xml`):

- A Path that is absolute or whose `..` leaves the root is reported as `IMFERNO/PathTraversal` and not read.
- A Path through a symbolic link that stays inside the root is followed and reported as the ST 429-9 A.2 `SymbolicLink` warning. A link whose target leaves the root, or cannot be resolved, is never followed: it is reported once, as `PathTraversal`, and the asset is not read.
- For every file the Asset Map locates, containment is checked again immediately before the file is opened: the Packing List, CPL, OPL and SCM documents, the size and manifest pass, the hash-progress total, both hashers, and MXF parsing. A directory or link swapped after loading is not followed out of the package; such a file is reported as an `IMFERNO/IoError`. An MXF track file is opened once, and the essence, RegXML and header parsers all read that open handle, never the path again.
- The top-level XML files of the package directory (read when it is loaded, such as `ASSETMAP.xml` and `VOLINDEX.xml`) are not containment-checked by path; instead a symbolic link is skipped when the directory is listed, and the read itself refuses a symbolic link (`O_NOFOLLOW` on unix; elsewhere the path is checked just before the open). A file swapped for a link between the listing and the read is not followed.
- Only regular files are opened. A FIFO, device or directory at an asset's path is reported as an `IMFERNO/IoError` ("not a regular file") and not read, so it cannot block or stall validation.
- An XML document is read up to 64 MiB, a limit that also holds while reading; a larger file is not treated as XML. The RegXML built from one MXF file's header metadata is capped at 64 MiB too; a larger conversion stops and is reported as `IMFERNO/RegXmlConversionFailed`.

Residual risk: containment is checked by path just before the open, not enforced by the open itself, so a link swapped in the short window between the check and the open is not caught. A hard link to a file outside the package cannot be detected by any path check. Validate packages from untrusted sources in a directory that other users cannot write to.

## Compliance flags

- `is_compliant` — `false` when `critical` or `errors` is non-empty
- `is_playable` — `false` when `critical` is non-empty
- `is_fully_validated` — `false` when part of the package was not validated,
  for example an ST 2067-203 S-ADM Extension Sequence
  (`IMFERNO:Cpl/ExtensionSequenceNotValidated`), or a package or document
  that failed to parse (`ParseError`, `PklParseError`,
  `XmlAssetParseError`), or a CPL imferno could not read
  (`IMFERNO:Package/CplUnparseable`). `is_compliant` then covers only what was checked.
  The summary reads `valid, not fully validated`, and SARIF carries
  `isFullyValidated`. Switching such a finding `off` with a rule
  override hides the message but keeps the flag `false`.

## Usage

### CLI

```sh
# Validate (hashes verified by default)
imferno validate /path/to/your.imp

# Skip hash verification for faster validation
imferno validate /path/to/your.imp --skip-hashes

# JSON output (full ValidationReport)
imferno validate /path/to/your.imp --format json

# CI mode — report only, always exit 0
imferno validate /path/to/your.imp --format json --exit-zero
```

The exit code is the same in every format: `0` = no errors, `1` = errors or
critical issues (or a package that cannot be loaded), `2` = invalid
arguments, `3` = the output could not be written, `4` = no errors but not
fully validated (only with `--require-full-validation`). See
[Exit codes](/imferno/pr-187/reference/cli.md#exit-codes).

```sh
```

The CLI also accepts `file://` URIs and (with `--features aws-s3`)
`s3://bucket/prefix/` URIs:

```bash
imferno validate file:///abs/path/to/your.imp
imferno validate s3://my-bucket/path/to/your.imp/
```

See the [CLI Reference](/imferno/pr-187/reference/cli.md) for all options.

### Rust

#### Structural validation

```rust
use imferno_core::package::{Imferno, ValidationOptions, read_dir};

let files = read_dir("/path/to/your.imp")?;
let report = Imferno::parse_and_validate(files, &ValidationOptions::default());

println!("{}", report.summary());
// "Validation Report: 0 critical, 1 errors, 2 warnings, 0 info"
```

#### Hash validation

```rust
let files = read_dir("/path/to/your.imp")?;
let pkg = Imferno::parse(files)?;
// Hashes are verified by default whenever the package is on disk.
let report = pkg.validate(&ValidationOptions::default());
// Presence and size only:
let report = pkg.validate(&ValidationOptions { skip_hashes: true, ..Default::default() });
```

#### Cloud storage (S3)

```rust
use imferno_core::package::{read, Imferno, ValidationOptions};
use imferno_core::storage::{s3::S3Storage, StorageUri};

let uri = StorageUri::parse("s3://my-bucket/path/to/imp/")?;
let storage = S3Storage::from_default()?;     // default AWS credential chain
let files = read(&uri, &storage)?;
let report = Imferno::parse_and_validate(files, &ValidationOptions::default());
```

Requires the `aws-s3` Cargo feature. Only XML manifest files are fetched
over the network; MXF essence files are not downloaded.

See the [Rust API Reference](/imferno/pr-187/reference/rust.md) for the full API surface.

### WASM

```typescript
import { validate } from '@imferno/wasm';

const result = await validate({
    'ASSETMAP.xml': assetmapXml,
    'PKL_abc.xml': pklXml,
    'CPL_def.xml': cplXml,
});

console.log(result.validation.is_compliant);
console.log(result.validation.errors);
```

See the [WASM API Reference](/imferno/pr-187/reference/wasm.md) for the full API surface.

### Node.js

#### Validate on disk

```javascript
import { validatePath } from '@imferno/node';

const result = validatePath('./my-imp');
console.log(result.validation.is_compliant);
```

#### Validate from strings

```javascript
import { validate } from '@imferno/node';

const result = validate({
    'ASSETMAP.xml': assetmapXml,
    'PKL_abc.xml': pklXml,
    'CPL_def.xml': cplXml,
});
```

See the [Node.js API Reference](/imferno/pr-187/reference/node.md) for the full API surface.

## Validation codes

Each issue carries its rule id (`rule`, e.g. `ST2067-2/FileNotFound`), the spec, edition and clause that were applied, a display code (e.g. `ST2067-2:2020:7.2/FileNotFound`), a human-readable message, severity, category, and optional location.

### Where a finding is

The `location` of a finding says where it is, as precisely as imferno knows:

| Field                                   | Meaning                                                                                                                                                                 |
| --------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `file`                                  | The file in the package, relative to its root: the CPL, Packing List, Asset Map, Volume Index, OPL, SCM or MXF track file.                                              |
| `line`, `column`                        | Line and column (1-based) of the element's start tag in an XML file.                                                                                                    |
| `path`                                  | Element path in the XML file, by local names, with `[n]` for the n-th of several elements of one name: `CompositionPlaylist/LocaleList/Locale[1]/RegionList/Region[1]`. |
| `offset`                                | Byte offset in an MXF file.                                                                                                                                             |
| `cpl_id`, `cpl_filename`, `cpl_title`   | The CPL the finding is about.                                                                                                                                           |
| `segment`, `sequence_id`, `resource_id` | The place in the composition: the Segment (0-based), the Sequence Id, and the Resource (0-based index or Id).                                                           |

The CLI and the playground print it as one line under the message:

```
error   Locale 1 has region '!!', which is not a valid region code.
        at CPL_41a2a2c7-7a6b-4d09-b42a-1be5c2bd8ce5.xml:227:35 · CompositionPlaylist/LocaleList/Locale[1]/RegionList/Region[1]
```

See the [Rule codes](/imferno/pr-187/reference/codes.md) reference for the full catalogue.
