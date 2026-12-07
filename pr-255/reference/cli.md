> For AI agents: the complete documentation index is available at /imferno/pr-255/llms.txt, the full documentation bundle is available at /imferno/pr-255/llms-full.txt.

# CLI Reference

## Install

imferno is a native Rust binary — fast, offline, no runtime. Install via Cargo or npm:

```bash
# Via Cargo (native Rust binary)
cargo install imferno

# Via npm (prebuilt binaries for all platforms)
npm install -g imferno

# Or run without installing
npx imferno@latest validate ./my-package
```

***

## `imferno validate`

Validate an IMF package against SMPTE ST 2067, or one document of a package
on its own.

```bash
imferno validate <PATH_OR_URI> [OPTIONS]
```

A directory (or a URI) is a package. A file is one XML document: see
[One document](#one-document).

The argument accepts a local filesystem path, a `file://` URI, or an
`s3://bucket/prefix/` URI. Bare paths are normalised to `file://`. The
prebuilt binaries (npm, GitHub Releases) include S3 support out of the
box; `cargo install imferno` defaults to FS-only — pass
`--features aws-s3` to opt in.

```bash
imferno validate ./my-imp
imferno validate file:///abs/path/to/my-imp
imferno validate s3://my-bucket/path/to/imp/
```

| Option                      | Description                                                                                                                                                                                                                                                                                                                                                                                                        |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `--as <TYPE>`               | What the path is: `package`, `assetmap`, `pkl`, `cpl`, `volindex`, `opl` or `scm`. Default: a directory is a package, a file is the document its root element names. A file is validated as the type given, also when its root element is another: a `DocumentTypeMismatch` error says what it is (see [One document](#one-document))                                                                              |
| `--with <PATH>`             | A package this one depends on (repeatable), such as the original package of a supplemental package. Track files its CPLs use are looked up in this package first, then in each `--with` package in the order given: the first package whose Packing List lists the track file is used; see [Supplemental packages](/imferno/pr-255/guide/packages.md#supplemental-packages). A package that cannot be read exits 2 |
| `--skip-hashes`             | Skip SHA-1/SHA-256 hash verification (hashes are verified by default). Presence and size are still checked                                                                                                                                                                                                                                                                                                         |
| `--hash-concurrency <N>`    | Number of files to hash in parallel (default: 8)                                                                                                                                                                                                                                                                                                                                                                   |
| `--rule <RULE=SEVERITY>`    | Inline rule severity override (repeatable). Severity: `off`, `info`, `warn`, `error`, `critical`                                                                                                                                                                                                                                                                                                                   |
| `--format <FORMAT>`         | Output format: `summary` (default), `markdown`, `csv`, `json`, `sarif`                                                                                                                                                                                                                                                                                                                                             |
| `--core-spec <SPEC>`        | Core spec version: `auto` (default), `v2013`, `v2016`, `v2020`                                                                                                                                                                                                                                                                                                                                                     |
| `--cpl-spec <SPEC>`         | Composition Playlist (ST 2067-3) edition: `auto` (default), `v2013`, `v2016`, `v2020`                                                                                                                                                                                                                                                                                                                              |
| `--iab-spec <SPEC>`         | IAB plug-in (ST 2067-201) edition: `auto` (default, newest, announced), `v2019`, `v2021`, `v2026`                                                                                                                                                                                                                                                                                                                  |
| `--app2e-spec <SPEC>`       | App profile: `auto` (default), `none`, `v2014`, `v2016`, `v2020`, `v2023`, `v2026`                                                                                                                                                                                                                                                                                                                                 |
| `--skip-disk-checks`        | Skip every disk read: asset existence, size and hash checks and MXF header checks (implies `--skip-hashes`; validates the XML documents only). The report then carries `IMFERNO:Package/DiskChecksNotRun` and `is_fully_validated` is `false`                                                                                                                                                                      |
| `--exit-zero`               | Exit 0 even when validation finds errors or the package cannot be loaded (report-only CI jobs). Invalid arguments still exit 2                                                                                                                                                                                                                                                                                     |
| `--require-full-validation` | Exit 4 when the package has no errors but was not fully validated (`is_fully_validated` is false, e.g. an S-ADM Extension Sequence was not checked, the MXF files were not read: S3 input, `--skip-disk-checks`, or one document was validated on its own). Errors still exit 1; `--exit-zero` still forces 0                                                                                                      |
| `--rules-config <PATH>`     | Path to a JSON rules config file                                                                                                                                                                                                                                                                                                                                                                                   |

### Examples

```bash
# Basic validation
imferno validate ./my-imp

# Markdown report — embeddable in PRs, Slack, Notion
imferno validate ./my-imp --format markdown

# CSV — one row per issue, importable into Excel or dashboards
imferno validate ./my-imp --format csv

# JSON — full ValidationResult (package + validation)
imferno validate ./my-imp --format json --exit-zero

# A supplemental package together with its original
imferno validate ./my-imp-vf --with ./my-imp-ov

# Skip hash verification for faster validation
imferno validate ./my-imp --skip-hashes

# Hash with 16 concurrent files (useful for network storage)
imferno validate ./my-imp --hash-concurrency 16

# Override rule severity inline
imferno validate ./my-imp --rule SegmentDuration=off --rule FileNotFound=critical

# Force specific spec versions
imferno validate ./my-imp --core-spec v2020 --app2e-spec v2023

# XML-only mode (skip disk I/O — useful for remote filesystems)
imferno validate ./my-imp --skip-disk-checks

# Custom rules config
imferno validate ./my-imp --rules-config rules.json

# S3 input — uses the default AWS credential chain
imferno validate s3://my-bucket/path/to/imp/

# One document on its own
imferno validate ./my-imp/CPL_def.xml
imferno validate ./my-imp/PKL_abc.xml --as pkl
```

### One document

Given a file, `imferno validate` validates that one document on its own: an
Asset Map, Packing List, Composition Playlist, Volume Index, Output Profile
List or Sidecar Composition Map. Its type is told from the local name of its
root element (`AssetMap`, `PackingList`, `CompositionPlaylist`,
`VolumeIndex`, `OutputProfileList`, `SidecarCompositionMap`), in any
namespace: a document in another namespace, such as a D-Cinema CPL, is still
read, and its own rules report the namespace. `--as` names the type instead.

A file is validated as the type `--as` names, also when its root element is
another: the report then has an `IMFERNO:Package/DocumentTypeMismatch` error
that says what the root element is, and the schema and reader of that type
report what is wrong with the document. That way a document whose root
element is misnamed, such as a CPL whose root element is `Composition`,
still gets its CPL findings:

```bash
imferno validate ./CPL_67be5fc8.xml            # exit 2: no type imferno knows
imferno validate ./CPL_67be5fc8.xml --as cpl   # the CPL schema and checks
```

A document is given as a local path. A URI (`file://`, `s3://`) is validated
as a package; one that names a single file exits 2 with the local path to
give instead.

What runs: the document's schema and its own rules, such as its structure,
its Ids, the Asset Map paths (Basic Map Profile), its signature and the
edition it follows. What does not run: anything that needs the other
documents or the package files. That is the references between the Asset
Map, the Packing Lists and the CPLs, the Track Files a CPL uses, presence,
size and hashes, and the MXF checks. Findings about documents that are not
there (no Asset Map, no Packing List) are not reported.

The report carries an `IMFERNO:Package/PackageChecksNotRun` info notice and
`is_fully_validated` is `false`, so `--require-full-validation` exits 4, as
for `DiskChecksNotRun`. The summary names the document instead of the
package; `--format json` adds `"document": { "kind": "cpl", "name":
"CPL_def.xml" }`. Every output format works.

These exit 2, with a message on stderr and nothing validated:

- without `--as`, a file whose root element is none of the six (the message says to use `--as`, or to validate the package directory);
- a file that is no XML document, is not UTF-8 (UTF-16 with or without a byte order mark included), or is larger than 64 MiB;
- `--as assetmap` (or another document type) on a directory, and `--as package` on a file;
- a URI that names a file, and `--as` with a document type on a URI;
- `--with` with a document.

### JSON field names

`--format json` uses three spellings, one per layer of the output:

- **The package** (`package`, and its Asset Map and Packing Lists): camelCase, such as `rootPath`, `assetMap`, `packingLists`, `compositionPlaylists`, `assetList`.
- **The report** (`validation` and each issue): snake_case, such as `is_compliant`, `is_fully_validated`, `rule_warnings`, and context keys such as `asset_uuid`.
- **The parsed CPL**: the CPL's own XML element names, such as `ContentTitle`, `EditRate` and `SegmentList`, with one `Segment` entry per element.

The JavaScript packages return the same values with camelCase field names throughout (`isCompliant`, `ruleWarnings`, `contentTitle`, `segmentList.segments`): see [Node.js](/imferno/pr-255/reference/node.md) and [WASM](/imferno/pr-255/reference/wasm.md). Rule codes, file names, UUIDs, severities and other values are the same in both.

### S3 support

The prebuilt CLI binaries (`npm install -g imferno` and the GitHub Release
binaries) include S3 support out of the box. `cargo install imferno`
defaults to FS-only; opt in with:

```bash
cargo install imferno --features aws-s3
```

The S3 backend uses the **default AWS credential chain**:

1. `AWS_ACCESS_KEY_ID` / `AWS_SECRET_ACCESS_KEY` / `AWS_SESSION_TOKEN`
2. `~/.aws/credentials` profile (`AWS_PROFILE` to pick one)
3. EC2 / ECS / EKS instance metadata service (IMDSv2)

For S3-compatible endpoints (MinIO, R2):

```bash
AWS_ENDPOINT_URL_S3=https://my-r2-endpoint.example.com
AWS_REGION=auto
imferno validate s3://my-bucket/path/to/imp/
```

Only XML manifest files (`ASSETMAP.xml`, `PKL_*.xml`, `CPL_*.xml`,
`VOLINDEX.xml`) are fetched over the network. MXF essence files are
**not** downloaded, so asset presence, size and hash checks and MXF header
checks do not run for S3 input. The report says so with an
`IMFERNO:Package/DiskChecksNotRun` info notice and `is_fully_validated` is
`false`. `--skip-disk-checks` gives the same notice and flag for a local
package. A document validated on its own carries
`IMFERNO:Package/PackageChecksNotRun` instead.

***

## `imferno cpl`

Show detailed CPL information.

```bash
imferno cpl <PATH> [OPTIONS]
```

| Option          | Description                                 |
| --------------- | ------------------------------------------- |
| `--uuid <UUID>` | CPL UUID (shows first CPL if not specified) |

### Examples

```bash
imferno cpl ./my-imp
imferno cpl ./my-imp --uuid urn:uuid:abcd1234-...
```

***

## Exit codes

The exit code is the same in every output format (`summary`, `markdown`,
`csv`, `json`, `sarif`), so CI can gate on it whatever it reads.

| Code | Meaning                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `0`  | No errors or critical issues (warnings and info do not count), or `--exit-zero` was given. A package that was not fully validated (`is_fully_validated: false`, shown as `valid, not fully validated` in the summary) also exits 0 unless `--require-full-validation` is given                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `1`  | Validation failed: at least one error or critical issue after `--rule` / `--rules-config` overrides. A package that cannot be read or parsed counts too: it is reported as a critical `IMFERNO:Package/ParseError` finding (in `json` / `sarif` as a normal report; in the text formats as `Error: …` with a hint on stderr). If the rules turn `ParseError` off or below error, the text formats print a warning instead and the exit code follows the findings. For `imferno cpl`: the CPL file or package cannot be read or parsed, or the package has no CPLs                                                                                                                                                       |
| `2`  | Invalid invocation: invalid arguments, an unknown or malformed `--rule`, an unreadable or invalid `--rules-config` file, a `--with` package that cannot be read or parsed; for one document, a file that is no UTF-8 XML document, or without `--as` of no type imferno knows, `--as` that does not fit the path, a URI, or `--with` (see [One document](#one-document)); for `imferno cpl`, a `--uuid` that names no CPL in the package                                                                                                                                                                                                                                                                                |
| `3`  | The output could not be written (for example stdout is on a full disk), or the report could not be serialised                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `4`  | Validation incomplete, only with `--require-full-validation`: no errors or critical issues, but the package was not fully validated (`is_fully_validated` is false, for example an ST 2067-203 S-ADM Extension Sequence imferno does not validate, the package files were not read (S3 input, `--skip-disk-checks`), or one document was validated on its own (`PackageChecksNotRun`); turning the notice `off` does not change this). Also given when the package, or one of its documents, could not be parsed and the rules turned that finding (`ParseError`, `PklParseError`) below error: the report says `is_fully_validated: false`. Errors and critical issues take precedence (`1`); `--exit-zero` forces `0` |

A reader that stops early is not an output error: in
`imferno validate ./my-imp -f json | head -1`, once `head` closes the pipe
imferno stops writing and exits quietly (nothing on stderr) with the code
the validation gives (`0`, `1` or `4`).

Rule overrides apply to every finding, including those from the hash pass
(`ChecksumMismatch`, `SizeMismatch`): `--rule ChecksumMismatch=warn` turns a
hash mismatch into a warning, so it no longer fails the run.

***

## Rules config

Create a `rules.json` to override severity levels:

```json
{
    "ST2067-2/FileNotFound": "critical",
    "ST2067-21:2023/AppIdMismatch": "off"
}
```

See [Configuration](/imferno/pr-255/guide/config.md) for details on available severities and typed code constants.
